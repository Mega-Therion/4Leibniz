"""Phase 10 cross-shard atomic commit and state synchronization reference model."""
from __future__ import annotations
from dataclasses import asdict, dataclass
import hashlib, json, time
from durable_log import OrderedLog

def digest(value): return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
@dataclass(frozen=True)
class TxReceipt:
    txid: str
    phase: str
    participants: tuple[str, ...]
    prepared: tuple[str, ...]
    committed: tuple[str, ...]
    aborted: tuple[str, ...]
    reason: str = ''
    receipt: str = ''

class Shard:
    def __init__(self, shard_id, initial=None):
        self.shard_id=shard_id; self.state=dict(initial or {}); self.log=OrderedLog(); self.prepared={}
    def prepare(self, txid, writes):
        if txid in self.prepared: return self.prepared[txid]['digest']==digest(writes)
        if any(k not in self.state and v is None for k,v in writes.items()): return False
        self.prepared[txid]={'writes':dict(writes),'digest':digest(writes),'phase':'prepared'}; return True
    def commit(self, txid):
        item=self.prepared.get(txid)
        if not item: return False
        self.state.update(item['writes']); self.log.append(txid, {'writes':item['writes'],'phase':'commit'}); item['phase']='committed'; return True
    def abort(self, txid):
        item=self.prepared.get(txid)
        if item: item['phase']='aborted'
        return True
    def snapshot(self): return {'shard_id':self.shard_id,'state':dict(self.state),'log':self.log.snapshot(),'state_hash':digest(self.state)}
    def sync(self, snapshot):
        if snapshot.get('shard_id') != self.shard_id: raise ValueError('wrong shard')
        recovered=OrderedLog(snapshot['log']['entries'])
        if digest(snapshot.get('state',{})) != snapshot.get('state_hash'): raise ValueError('state hash mismatch')
        self.state=dict(snapshot.get('state',{})); self.log=recovered; self.prepared={}; return self.snapshot()


def _apply_native_shards(shards, rows):
    for row in rows:
        shard_id = row["shard_id"]
        shard = shards[shard_id]
        shard.state = dict(row["state"])
        shard.prepared = dict(row.get("prepared", {}))
        shard.log.recover(row["log"]["entries"])


def _native_api():
    try:
        from archon_kernel_native import (
            atomic_commit_cross_shard_native,
            cross_shard_native_available,
            recover_cross_shard_native,
        )
    except ImportError:
        return None
    if not cross_shard_native_available():
        return None
    return atomic_commit_cross_shard_native, recover_cross_shard_native


def _atomic_commit_reference(txid, shards, writes_by_shard, reachable=None):
    reachable=set(shards) if reachable is None else set(reachable); ids=tuple(shards); prepared=[]
    for sid in ids:
        if sid not in reachable or not shards[sid].prepare(txid,writes_by_shard.get(sid,{})):
            for p in prepared: shards[p].abort(txid)
            return asdict(TxReceipt(txid,'aborted',ids,tuple(prepared),(),tuple(prepared),'partition or prepare failure',digest({'txid':txid,'phase':'aborted','prepared':prepared})))
        prepared.append(sid)
    committed=[]
    for sid in ids:
        if sid not in reachable: return asdict(TxReceipt(txid,'in_doubt',ids,tuple(prepared),tuple(committed),tuple(), 'partition during commit', digest({'txid':txid,'phase':'in_doubt','prepared':prepared})))
        shards[sid].commit(txid); committed.append(sid)
    return asdict(TxReceipt(txid,'committed',ids,tuple(prepared),tuple(committed),(),'',digest({'txid':txid,'phase':'committed','committed':committed})))


def atomic_commit(txid, shards, writes_by_shard, reachable=None):
    native = _native_api()
    if native is None:
        return _atomic_commit_reference(txid, shards, writes_by_shard, reachable)
    result = native[0](txid, shards, writes_by_shard, reachable)
    _apply_native_shards(shards, result["shards"])
    receipt = result["receipt"]
    # Preserve the Python reference API: TxReceipt uses tuples, while JSON
    # decoding from the native ABI naturally produces lists.
    for field in ("participants", "prepared", "committed", "aborted"):
        receipt[field] = tuple(receipt[field])
    return receipt


def _recover_in_doubt_reference(txid, shards, decision):
    if decision not in ('commit','abort'): raise ValueError('invalid coordinator decision')
    changed=[]
    for shard in shards.values():
        if txid in shard.prepared:
            (shard.commit if decision=='commit' else shard.abort)(txid); changed.append(shard.shard_id)
    return {'txid':txid,'decision':decision,'resolved_shards':changed,'receipt':digest({'txid':txid,'decision':decision,'resolved':changed})}


def recover_in_doubt(txid, shards, decision):
    native = _native_api()
    if native is None:
        return _recover_in_doubt_reference(txid, shards, decision)
    result = native[1](txid, shards, decision)
    _apply_native_shards(shards, result["shards"])
    return {key: result[key] for key in ("txid", "decision", "resolved_shards", "receipt")}




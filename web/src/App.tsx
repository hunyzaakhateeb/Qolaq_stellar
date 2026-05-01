import React, { useMemo, useState } from 'react';
import {
  DEFAULTS,
  connectFreighter,
  invokeContract,
  readContractValue,
  scvAddress,
  scvBytesUtf8,
  scvI128,
} from './soroban';
import { scValToNative, xdr } from '@stellar/stellar-sdk';

function scValToString(v: xdr.ScVal): string {
  try {
    const native = scValToNative(v);
    if (typeof native === 'bigint') return native.toString();
    if (native instanceof Uint8Array) return new TextDecoder().decode(native);
    if (typeof native === 'string') return native;
    return JSON.stringify(native, null, 2);
  } catch {
    return v.toXDR('base64');
  }
}

export default function App() {
  const [rpcUrl, setRpcUrl] = useState(DEFAULTS.rpcUrl);
  const [networkPassphrase, setNetworkPassphrase] = useState<string>(DEFAULTS.networkPassphrase);
  const [contractId, setContractId] = useState('');

  const [pubKey, setPubKey] = useState<string>('');
  const [status, setStatus] = useState<string>('');
  const [lastTx, setLastTx] = useState<string>('');

  const [contributeAmount, setContributeAmount] = useState('100');
  const [claimAmount, setClaimAmount] = useState('10');
  const [claimMemo, setClaimMemo] = useState('healthcare');

  const canCall = useMemo(() => {
    return rpcUrl.trim() && networkPassphrase.trim() && contractId.trim() && pubKey.trim();
  }, [rpcUrl, networkPassphrase, contractId, pubKey]);

  async function onConnect() {
    setStatus('Connecting to Freighter...');
    setLastTx('');
    try {
      const pk = await connectFreighter();
      setPubKey(pk);
      setStatus('Wallet connected.');
    } catch (e: any) {
      setStatus(e?.message ?? String(e));
    }
  }

  async function onReadPoolBalance() {
    setStatus('Reading pool balance...');
    setLastTx('');
    try {
      const val = await readContractValue({
        rpcUrl,
        networkPassphrase,
        contractId,
        method: 'get_pool_balance',
        args: [],
      });
      setStatus(`Pool balance (raw): ${scValToString(val)}`);
    } catch (e: any) {
      setStatus(e?.message ?? String(e));
    }
  }

  async function onContribute() {
    setStatus('Submitting contribute tx...');
    setLastTx('');
    try {
      const res = await invokeContract({
        rpcUrl,
        networkPassphrase,
        contractId,
        method: 'contribute',
        args: [scvAddress(pubKey), scvI128(contributeAmount)],
        publicKey: pubKey,
      });
      setLastTx(res.txHash);
      setStatus('Contribution submitted.');
    } catch (e: any) {
      setStatus(e?.message ?? String(e));
    }
  }

  async function onClaim() {
    setStatus('Submitting claim tx...');
    setLastTx('');
    try {
      const res = await invokeContract({
        rpcUrl,
        networkPassphrase,
        contractId,
        method: 'claim',
        args: [scvAddress(pubKey), scvI128(claimAmount), scvBytesUtf8(claimMemo)],
        publicKey: pubKey,
      });
      setLastTx(res.txHash);
      setStatus('Claim submitted (auto-paid if eligible).');
    } catch (e: any) {
      setStatus(e?.message ?? String(e));
    }
  }

  return (
    <div className="container">
      <h1>Qolaq</h1>
      <div className="small">
        Mutual aid pool on Soroban: contribute → claim (auto-settle by rules).
      </div>

      <div className="grid">
        <div className="card">
          <b>Network</b>
          <div className="row">
            <div>RPC URL</div>
            <input value={rpcUrl} onChange={(e) => setRpcUrl(e.target.value)} />
          </div>
          <div className="row">
            <div>Network passphrase</div>
            <input
              value={networkPassphrase}
              onChange={(e) => setNetworkPassphrase(e.target.value)}
            />
          </div>
          <div className="row">
            <div>Contract ID</div>
            <input
              value={contractId}
              onChange={(e) => setContractId(e.target.value)}
              placeholder="C..."
            />
          </div>
          <div className="actions">
            <button onClick={onConnect}>Connect Freighter</button>
            <button onClick={onReadPoolBalance} disabled={!rpcUrl || !networkPassphrase || !contractId}>
              Read pool balance
            </button>
          </div>
          <div className="small">Wallet: {pubKey ? pubKey : '(not connected)'}</div>
        </div>

        <div className="card">
          <b>Contribute</b>
          <div className="row">
            <div>Amount (i128)</div>
            <input value={contributeAmount} onChange={(e) => setContributeAmount(e.target.value)} />
          </div>
          <div className="actions">
            <button onClick={onContribute} disabled={!canCall}>
              Contribute
            </button>
          </div>
          <div className="small">Your wallet will authorize the token transfer.</div>
        </div>

        <div className="card">
          <b>Claim</b>
          <div className="row">
            <div>Amount (i128)</div>
            <input value={claimAmount} onChange={(e) => setClaimAmount(e.target.value)} />
          </div>
          <div className="row">
            <div>Memo</div>
            <input value={claimMemo} onChange={(e) => setClaimMemo(e.target.value)} />
          </div>
          <div className="actions">
            <button onClick={onClaim} disabled={!canCall}>
              Submit claim
            </button>
          </div>
        </div>

        <div className="card">
          <b>Status</b>
          <pre>{status || '(idle)'}</pre>
          {lastTx ? (
            <div className="small">Last tx hash: {lastTx}</div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

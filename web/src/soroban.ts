import {
  Account,
  Contract,
  Networks,
  TransactionBuilder,
  rpc,
  nativeToScVal,
  xdr,
} from '@stellar/stellar-sdk';
import { isConnected, requestAccess, signTransaction } from '@stellar/freighter-api';

export type NetworkConfig = {
  rpcUrl: string;
  networkPassphrase: string;
};

export type InvokeResult = {
  txHash: string;
  resultXdr?: string;
};

export async function connectFreighter(): Promise<string> {
  const c = await isConnected();
  if (!c?.isConnected) throw new Error('Freighter is not available or not connected.');

  const access = await requestAccess();
  if (access?.error) throw new Error(JSON.stringify(access.error));
  if (!access?.address) throw new Error('No address returned by Freighter.');
  return access.address;
}

export async function readContractValue(params: {
  rpcUrl: string;
  networkPassphrase: string;
  contractId: string;
  method: string;
  args: xdr.ScVal[];
}): Promise<xdr.ScVal> {
  const server = new rpc.Server(params.rpcUrl, { allowHttp: true });

  // Read-only simulation: Soroban RPC can simulate without a funded account.
  // We use a synthetic source account with sequence "0".
  const { Keypair } = await import('@stellar/stellar-sdk');
  const kp = Keypair.random();
  const account = new Account(kp.publicKey(), '0');

  const contract = new Contract(params.contractId);
  const op = contract.call(params.method, ...params.args);

  const tx = new TransactionBuilder(account, {
    fee: '100000',
    networkPassphrase: params.networkPassphrase,
  })
    .addOperation(op)
    .setTimeout(60)
    .build();

  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  if (rpc.Api.isSimulationRestore(sim)) {
    throw new Error('Simulation requires restoration (restorePreamble present).');
  }

  const val = sim.result?.retval;
  if (!val) {
    throw new Error('No return value from simulation.');
  }
  return val;
}

export async function invokeContract(params: {
  rpcUrl: string;
  networkPassphrase: string;
  contractId: string;
  method: string;
  args: xdr.ScVal[];
  publicKey: string;
}): Promise<InvokeResult> {
  const server = new rpc.Server(params.rpcUrl, { allowHttp: true });

  const account = await server.getAccount(params.publicKey);
  const contract = new Contract(params.contractId);
  const op = contract.call(params.method, ...params.args);

  const tx = new TransactionBuilder(account, {
    fee: '100000',
    networkPassphrase: params.networkPassphrase,
  })
    .addOperation(op)
    .setTimeout(60)
    .build();

  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  if (rpc.Api.isSimulationRestore(sim)) {
    throw new Error('Simulation requires restoration (restorePreamble present).');
  }

  const prepared = rpc.assembleTransaction(tx, sim).build();

  const signed = await signTransaction(prepared.toXDR(), {
    networkPassphrase: params.networkPassphrase,
  });
  if (signed?.error) throw new Error(JSON.stringify(signed.error));
  if (!signed?.signedTxXdr) throw new Error('Freighter did not return signedTxXdr.');

  const signedTx = TransactionBuilder.fromXDR(
    signed.signedTxXdr,
    params.networkPassphrase
  ) as any;

  const send = await server.sendTransaction(signedTx);
  if (send.status === 'ERROR') {
    const xdrStr = send.errorResult?.toXDR('base64');
    throw new Error(xdrStr ?? 'Transaction failed');
  }

  // Wait for confirmation
  const hash = send.hash;
  let get = await server.getTransaction(hash);
  while (get.status === rpc.Api.GetTransactionStatus.NOT_FOUND) {
    await new Promise((r) => setTimeout(r, 1000));
    get = await server.getTransaction(hash);
  }

  if (get.status !== rpc.Api.GetTransactionStatus.SUCCESS) {
    const xdrStr = (get as any).resultXdr?.toXDR?.('base64');
    throw new Error(xdrStr ?? 'Transaction not successful');
  }

  return { txHash: hash, resultXdr: get.resultXdr.toXDR('base64') };
}

export function scvAddress(address: string): xdr.ScVal {
  return nativeToScVal(address, { type: 'address' });
}

export function scvI128(n: string): xdr.ScVal {
  return nativeToScVal(BigInt(n), { type: 'i128' });
}

export function scvU32(n: number): xdr.ScVal {
  return nativeToScVal(n >>> 0, { type: 'u32' });
}

export function scvBytesUtf8(s: string): xdr.ScVal {
  return nativeToScVal(new TextEncoder().encode(s), { type: 'bytes' });
}

export const DEFAULTS = {
  rpcUrl: 'https://soroban-testnet.stellar.org',
  networkPassphrase: Networks.TESTNET,
};

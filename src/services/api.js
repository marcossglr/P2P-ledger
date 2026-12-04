/**
 * Capa unificada de clientes y llamadas a la API de P2P Ledger.
 * En Tauri Desktop nativo invoca directamente comandos Rust en memoria.
 */
import { invoke } from '@tauri-apps/api/core';

export const isTauriDesktop = () => {
  if (typeof window === 'undefined') return false;
  return Boolean(window.__TAURI__?.core?.invoke || window.__TAURI_INTERNALS__?.invoke);
};

async function invokeCommand(command, args, fallback = null) {
  if (isTauriDesktop()) {
    return args !== undefined ? invoke(command, args) : invoke(command);
  }
  return typeof fallback === 'function' ? fallback() : fallback;
}

// ==========================================
// ESTADO Y SALUD DEL SISTEMA
// ==========================================
export const healthApi = {
  check: () =>
    invokeCommand('get_system_health', undefined, {
      status: 'healthy',
      mode: 'web_dev',
      stored_orders: 0,
      stored_real_orders: 0,
      stored_demo_orders: 0,
      stored_in_progress_orders: 0,
      binance_api_configured: false,
    }),
};

// ==========================================
// BINANCE API & CONFIGURACIÓN
// ==========================================
export const binanceApi = {
  getConfig: () =>
    invokeCommand('get_binance_config', undefined, { configured: false, masked_api_key: '' }),

  saveConfig: (apiKey, apiSecret) =>
    invokeCommand(
      'save_binance_config',
      { payload: { api_key: apiKey, api_secret: apiSecret } },
      { status: 'saved', configured: true, masked_api_key: 'Configurada' }
    ),

  deleteConfig: () =>
    invokeCommand('delete_binance_config', undefined, { status: 'deleted', configured: false, masked_api_key: '' }),

  getFundingWallet: () =>
    invokeCommand('get_funding_wallet', undefined, { asset: 'USDT', free: 0, locked: 0, total: 0, source: 'LOCAL' }),

  setFundingWalletManual: (free, locked) =>
    invokeCommand(
      'set_funding_wallet_manual',
      { payload: { free: Number(free) || 0, locked: Number(locked) || 0 } },
      { asset: 'USDT', free, locked, total: (Number(free) || 0) + (Number(locked) || 0) }
    ),

  getMyAds: () => invokeCommand('get_my_ads', undefined, []),
  getStoredMyAds: () => invokeCommand('get_stored_my_ads', undefined, []),
  getMyAdDetail: (advNo) => invokeCommand('get_my_ad_detail', { advNo: String(advNo) }, null),

  getPublicMarketConfig: () =>
    invokeCommand('get_public_market_config', undefined, {
      fiat: 'VES',
      asset: 'USDT',
      trade_type: 'BUY',
      payment_methods: [],
      rows: 10,
    }),

  savePublicMarketConfig: (payload) => invokeCommand('save_public_market_config', { payload }, payload),

  syncOrders: (payload = {}) =>
    invokeCommand('sync_binance_orders', { payload }, () => ({
      status: 'synced',
      sync_mode: 'MOCK',
      fetched_count: 0,
      new_orders: 0,
      updated_orders: 0,
      has_in_progress: false,
      in_progress_count: 0,
      last_synced_at: new Date().toLocaleTimeString(),
      period: 'Modo Web Mock',
    })),

  setPollerConfig: (payload = {}) => invokeCommand('set_poller_config', { payload }, null),
  triggerPollerWake: (payload = {}) => invokeCommand('trigger_poller_wake', { payload }, null),

  getPublicMarketStats: (params = {}) =>
    invokeCommand(
      'get_public_market_stats',
      {
        query: {
          asset: params.asset || null,
          fiat: params.fiat || null,
          bank: params.bank || null,
          amount: params.amount ? Number(params.amount) : null,
          only_merchants: Boolean(params.only_merchants),
        },
      },
      () => ({
        asset: params.asset || 'USDT',
        fiat: params.fiat || 'VES',
        buy: { stats: {}, total_reported: 0, ads: [] },
        sell: { stats: {}, total_reported: 0, ads: [] },
        spread: { absolute: null, percent: null },
        latency_ms: 0,
        fetched_at: new Date().toISOString(),
      })
    ),

  getPaymentMethods: (fiat = 'VES') =>
    invokeCommand('get_payment_methods', { fiat }, { fiat: fiat || 'VES', total: 0, methods: [] }),

  getCryptoAssets: (fiat = 'VES') =>
    invokeCommand('get_crypto_assets', { fiat }, {
      fiat: fiat || 'VES',
      total: 1,
      assets: [{ id: 'USDT', label: 'USDT', name: 'Tether' }],
    }),
};

// ==========================================
// OPERACIONES P2P & ANALYTICS
// ==========================================
export const operationsApi = {
  getOperations: (params = {}) =>
    invokeCommand(
      'get_operations',
      {
        params: {
          order_type: params.order_type || null,
          order_status: params.order_status || null,
          asset: params.asset || null,
          fiat_currency: params.fiat_currency || 'VES',
          start_date: params.start_date || null,
          end_date: params.end_date || null,
          only_today: params.only_today != null ? Boolean(params.only_today) : null,
          search: params.search || null,
        },
      },
      { orders: [], analytics: {}, total_stored_orders: 0 }
    ),

  getInProgressOrders: () => invokeCommand('get_in_progress_orders', undefined, []),
  seedDemo: () => invokeCommand('seed_demo_operations', undefined, 0),
  clearOperations: (onlyDemo = false) => invokeCommand('clear_operations', { onlyDemo }, 0),
  systemReset: (payload) => invokeCommand('system_reset', { payload }, { status: 'success' }),

  updatePaymentChannel: (orderId, paymentChannel) =>
    invokeCommand('update_payment_channel', {
      payload: { order_id: Number(orderId), payment_channel: paymentChannel },
    }),

  getExportUrl: () => '#',
};

// ==========================================
// INVENTARIO BANCARIO
// ==========================================
export const bankInventoryApi = {
  getInventory: () => invokeCommand('get_bank_inventory', undefined, { accounts: [], consolidated: {} }),
  syncBinanceMethods: () => invokeCommand('get_bank_inventory'),
  createAccount: (payload) => invokeCommand('create_bank_account', { payload }),
  updateAccount: (accountId, payload) =>
    invokeCommand('update_bank_account', { accountId: Number(accountId), payload }),
  deleteAccount: (accountId) => invokeCommand('delete_bank_account', { accountId: Number(accountId) }),
  assignOrder: (orderId, bankAccountId) =>
    invokeCommand('assign_order_to_bank', {
      payload: {
        order_id: Number(orderId),
        bank_account_id: bankAccountId ? Number(bankAccountId) : null,
      },
    }),
};

// ==========================================
// IMPORTACIÓN CSV & RESPALDOS
// ==========================================
export const reconciliationApi = {
  uploadBinanceCsv: async (formData) => {
    if (!isTauriDesktop()) {
      return { filename: 'mock.csv', total_rows_raw: 0, valid_rows: 0, new_orders: 0, updated_orders: 0 };
    }
    const file = formData.get('file');
    if (!file) throw new Error('No se encontró el archivo CSV en el formulario');
    const text = await file.text();
    return invoke('import_binance_csv', {
      csvText: text,
      filename: file.name || 'binance_orders.csv',
    });
  },
};

export const backupsApi = {
  list: () =>
    invokeCommand('get_backups_list', undefined, {
      status: 'success',
      current_db_size_bytes: 0,
      current_db_size_kb: 0,
      current_db_size_mb: 0,
      backups: [],
    }),

  create: () =>
    invokeCommand('create_db_backup', undefined, {
      status: 'success',
      filename: 'backup_mock.db',
      size_mb: 0.1,
      message: 'Backup creado',
    }),

  restore: async (filename) => {
    const message = await invokeCommand('restore_db_backup', { filename }, 'Restaurado correctamente');
    return { status: 'success', message };
  },

  delete: (filename) => invokeCommand('delete_db_backup', { filename }),

  upload: async (formData) => {
    if (!isTauriDesktop()) {
      return { status: 'success', filename: 'backup.db', size_mb: 0.1, message: 'Copia importada' };
    }
    const file = formData.get('file');
    if (!file) throw new Error('No se encontró archivo en el formulario');
    const buffer = await file.arrayBuffer();
    const fileBytes = Array.from(new Uint8Array(buffer));
    return invoke('upload_db_backup', {
      filename: file.name || 'backup.db',
      fileBytes,
    });
  },

  downloadBackup: async (filename) => {
    if (!isTauriDesktop()) return;
    const bytes = await invoke('export_db_backup', { filename });
    const blob = new Blob([new Uint8Array(bytes)], { type: 'application/x-sqlite3' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  },
};

// ==========================================
// WORKSPACES / PERFILES
// ==========================================
export const workspacesApi = {
  list: () =>
    invokeCommand('get_workspaces', undefined, {
      active_workspace_id: 'default',
      workspaces: [
        {
          id: 'default',
          name: 'Principal',
          description: 'Espacio de trabajo principal',
          created_at: '',
          is_active: true,
          is_default: true,
          db_size_mb: 0,
        },
      ],
    }),

  create: (name, description = '') => invokeCommand('create_workspace', { name, description }),
  switch: (workspaceId) => invokeCommand('switch_workspace', { workspaceId }),
  update: (workspaceId, name, description = '') =>
    invokeCommand('update_workspace', { workspaceId, name, description }),
  delete: (workspaceId) => invokeCommand('delete_workspace', { workspaceId }),
};

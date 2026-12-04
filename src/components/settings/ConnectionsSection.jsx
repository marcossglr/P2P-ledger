import React, { useState } from 'react';
import { Building2, Globe, ChevronRight } from 'lucide-react';
import BinancePrivateApiSection from './BinancePrivateApiSection';
import { Button, Badge } from '../ui';

export default function ConnectionsSection({
  health = {},
  syncIntervalSeconds = 60,
  onChangeSyncInterval,
  onSyncComplete,
  onNavigateTreasury,
  setMessage,
  setError,
}) {
  const [selectedProvider, setSelectedProvider] = useState('BINANCE');
  const apiConfigured = Boolean(health.binance_api_configured);

  return (
    <div className="space-y-4">
      {/* Selector Sintetizado de Proveedores de Conexión */}
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
        <button
          type="button"
          onClick={() => setSelectedProvider('BINANCE')}
          className={`flex items-center justify-between rounded-xl border p-3 text-left transition-all cursor-pointer ${
            selectedProvider === 'BINANCE'
              ? 'border-amber-500/50 bg-amber-500/10 shadow-xs'
              : 'border-slate-800 bg-slate-900/60 hover:border-slate-700 hover:bg-slate-900'
          }`}
        >
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-amber-500/15 border border-amber-500/35 text-amber-400 shrink-0">
              <svg className="h-4 w-4 fill-amber-400" viewBox="0 0 24 24">
                <path d="M12 3.02L7.04 7.98l2.48 2.48L12 7.98l2.48 2.48 2.48-2.48L12 3.02zM3.02 12l2.48-2.48 2.48 2.48-2.48 2.48L3.02 12zm8.98 8.98l-4.96-4.96 2.48-2.48 2.48 2.48 2.48-2.48 2.48 2.48-4.96 4.96zM18.5 12l2.48-2.48L23.46 12l-2.48 2.48-2.48-2.48zM12 9.94L9.94 12 12 14.06 14.06 12 12 9.94z" />
              </svg>
            </div>
            <div>
              <span className="text-xs font-bold text-white block leading-tight">Binance P2P</span>
              <span className="text-xs text-slate-400 mt-0.5 block">Órdenes & Mercado</span>
            </div>
          </div>
          {apiConfigured ? (
            <Badge variant="success" dot size="xs">
              Conectado
            </Badge>
          ) : (
            <Badge variant="warning" dot size="xs">
              Configurar
            </Badge>
          )}
        </button>

        <button
          type="button"
          onClick={() => setSelectedProvider('BANKS_API')}
          className={`flex items-center justify-between rounded-xl border p-3 text-left transition-all cursor-pointer ${
            selectedProvider === 'BANKS_API'
              ? 'border-amber-500/50 bg-amber-500/10 shadow-xs'
              : 'border-slate-800 bg-slate-900/60 hover:border-slate-700 hover:bg-slate-900'
          }`}
        >
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-slate-800 border border-slate-700 text-slate-300 shrink-0">
              <Building2 className="h-4 w-4" />
            </div>
            <div>
              <span className="text-xs font-bold text-white block leading-tight">Bancos en Bs</span>
              <span className="text-xs text-slate-400 mt-0.5 block">SMS & Webhooks</span>
            </div>
          </div>
          <Badge variant="default" size="xs">
            Próximamente
          </Badge>
        </button>

        <button
          type="button"
          onClick={() => setSelectedProvider('OTHER_EXCHANGES')}
          className={`flex items-center justify-between rounded-xl border p-3 text-left transition-all cursor-pointer ${
            selectedProvider === 'OTHER_EXCHANGES'
              ? 'border-amber-500/50 bg-amber-500/10 shadow-xs'
              : 'border-slate-800 bg-slate-900/60 hover:border-slate-700 hover:bg-slate-900'
          }`}
        >
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-slate-800 border border-slate-700 text-slate-300 shrink-0">
              <Globe className="h-4 w-4" />
            </div>
            <div>
              <span className="text-xs font-bold text-white block leading-tight">Otros Exchanges</span>
              <span className="text-xs text-slate-400 mt-0.5 block">Bybit / El Dorado</span>
            </div>
          </div>
          <Badge variant="default" size="xs">
            En Roadmap
          </Badge>
        </button>
      </div>

      {selectedProvider === 'BINANCE' && (
        <BinancePrivateApiSection
          health={health}
          syncIntervalSeconds={syncIntervalSeconds}
          onChangeSyncInterval={onChangeSyncInterval}
          onSyncComplete={onSyncComplete}
          setMessage={setMessage}
          setError={setError}
        />
      )}

      {selectedProvider === 'BANKS_API' && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 shadow-sm space-y-4">
          <div className="flex items-center gap-3 border-b border-slate-800 pb-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-slate-800 border border-slate-700 text-slate-300">
              <Building2 className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">Integración Directa Bancaria</h3>
              <p className="text-xs text-slate-400">
                Captura automática de transferencias y pagos móviles en Bolívares
              </p>
            </div>
          </div>

          <div className="space-y-3 text-xs text-slate-300 leading-relaxed max-w-2xl">
            <p>
              Estamos desarrollando módulos de integración para procesar de manera automática los movimientos entrantes y salientes de tus cuentas bancarias nacionales (Banesco, Mercantil, Provincial, Banco de Venezuela, Bancamiga, etc.).
            </p>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-2">
              <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5 space-y-1">
                <span className="text-xs font-bold text-slate-200 block">Lectura de Notificaciones SMS / Email</span>
                <p className="text-[11px] text-slate-400">
                  Recepción de alertas bancarias para conciliar referencias en tiempo real sin salir de la app.
                </p>
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5 space-y-1">
                <span className="text-xs font-bold text-slate-200 block">Webhooks Locales</span>
                <p className="text-[11px] text-slate-400">
                  Conecta tus bots de mensajería o servicios de pasarela para alimentar tu libro de caja en Bs.
                </p>
              </div>
            </div>
            {onNavigateTreasury && (
              <div className="pt-3">
                <Button type="button" variant="secondary" size="sm" onClick={onNavigateTreasury}>
                  <span>Ir a Tesorería y Cuentas Bancarias</span>
                  <ChevronRight className="h-4 w-4" />
                </Button>
              </div>
            )}
          </div>
        </div>
      )}

      {selectedProvider === 'OTHER_EXCHANGES' && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 shadow-sm space-y-4">
          <div className="flex items-center gap-3 border-b border-slate-800 pb-4">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-slate-800 border border-slate-700 text-slate-300">
              <Globe className="h-5 w-5" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">Soporte Multi-Exchange</h3>
              <p className="text-xs text-slate-400">
                Conexión con mercados secundarios y otros CEX para consolidación global
              </p>
            </div>
          </div>

          <div className="space-y-3 text-xs text-slate-300 leading-relaxed max-w-2xl">
            <p>
              El motor del reconciliador está preparado para recibir transacciones de plataformas como Bybit P2P, El Dorado, Zinli y KuCoin para unificar tu costo promedio ponderado (WAC) y saldo de tesorería sin importar dónde operes.
            </p>
            <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5">
              <span className="text-xs font-bold text-slate-200 block mb-1">
                ¿Deseas que prioricemos una plataforma específica?
              </span>
              <p className="text-[11px] text-slate-400">
                Mientras tanto, puedes importar cualquier operación de otras plataformas cargando reportes compatibles en la sección de Base de Datos y Respaldo.
              </p>
            </div>
            <div className="pt-2">
              <Button type="button" variant="secondary" size="sm" onClick={() => setSelectedProvider('BINANCE')}>
                <span>Volver a la Conexión de Binance</span>
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

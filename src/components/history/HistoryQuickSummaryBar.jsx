import React from 'react';
import { normalizeKpiMetrics } from '../../utils/operationsMetrics';

export default function HistoryQuickSummaryBar({
  stats = {},
  orders = [],
  selectedAsset = 'USDT',
  fiat = 'VES',
  fmtUsdt = (n) => String(n),
  fmtFiat = (n) => String(n),
  fmtRate = (n) => String(n),
}) {
  const m = normalizeKpiMetrics(stats, orders);

  const profitColor = m.isProfit
    ? 'text-emerald-400'
    : m.isLoss
    ? 'text-rose-400'
    : 'text-slate-200';

  return (
    <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800/80 bg-slate-900/90 px-3.5 py-2 text-xs shadow-xs">
      <div className="flex flex-wrap items-center gap-4">
        {/* Volumen Ciclo */}
        <div className="flex items-center gap-1.5">
          <span className="text-slate-400 font-medium">Vol. Ciclado:</span>
          <span className="font-semibold text-slate-100 tabular-nums font-mono">
            {fmtUsdt(m.matchedCrypto)} {selectedAsset}
          </span>
        </div>

        <div className="h-3 w-px bg-slate-800 hidden sm:block" />

        {/* Órdenes */}
        <div className="flex items-center gap-1.5">
          <span className="text-slate-400 font-medium">Órdenes:</span>
          <span className="font-semibold text-slate-100 tabular-nums font-mono">
            {m.completedOrdersCount}
          </span>
          <span className="text-[11px] text-slate-400">
            ({m.buyOrdersCount} compras / {m.sellOrdersCount} ventas)
          </span>
        </div>

        <div className="h-3 w-px bg-slate-800 hidden md:block" />

        {/* Tasas WAC / WAP */}
        <div className="hidden md:flex items-center gap-2 text-slate-400">
          <span>Tasa Compra:</span>
          <span className="font-medium text-slate-200 tabular-nums font-mono">
            {m.wacBuy > 0 ? fmtRate(m.wacBuy) : '—'}
          </span>
          <span className="text-slate-600">|</span>
          <span>Tasa Venta:</span>
          <span className="font-medium text-slate-200 tabular-nums font-mono">
            {m.wapSell > 0 ? fmtRate(m.wapSell) : '—'}
          </span>
        </div>
      </div>

      {/* P&L Neto Resumido */}
      <div className="flex items-center gap-2">
        <span className="text-slate-400 font-medium">P&L Neto:</span>
        <span className={`font-bold tabular-nums font-mono ${profitColor}`}>
          {m.isProfit ? '+' : ''}
          {fmtUsdt(m.netProfitCrypto)} {selectedAsset}
        </span>
        <span className="text-[11px] font-mono tabular-nums text-slate-400">
          ({m.netProfitFiat > 0.005 ? '+' : ''}{fmtFiat(m.netProfitFiat)} {fiat})
        </span>
        {m.matchedCrypto > 0 && (
          <span
            className={`text-[11px] font-mono tabular-nums px-1.5 py-0.5 rounded-md ${
              m.netMarginPct > 0.005
                ? 'bg-emerald-500/10 text-emerald-400 border border-emerald-500/20'
                : m.netMarginPct < -0.005
                ? 'bg-rose-500/10 text-rose-400 border border-rose-500/20'
                : 'bg-slate-800 text-slate-400'
            }`}
          >
            {m.netMarginPct > 0.005 ? '+' : ''}
            {m.netMarginPct.toFixed(2).replace('.', ',')}%
          </span>
        )}
      </div>
    </div>
  );
}

import React, { useMemo, memo } from 'react';
import {
  ArrowDownRight,
  ArrowUpRight,
} from 'lucide-react';
import { Card, InfoPopover } from '../ui';
import { normalizeKpiMetrics } from '../../utils/operationsMetrics';

// Formateadores numéricos locales consistentes con es-ES (coma decimal)
const pctFormatter1 = new Intl.NumberFormat('es-ES', {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});
const pctFormatter2 = new Intl.NumberFormat('es-ES', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});
const ratioFormatter4 = new Intl.NumberFormat('es-ES', {
  minimumFractionDigits: 4,
  maximumFractionDigits: 4,
});

function cleanZero(n, eps = 0.005) {
  const num = Number(n || 0);
  return Math.abs(num) < eps ? 0 : num;
}

function fmtPct(n, digits = 2) {
  const cleaned = cleanZero(n, digits === 1 ? 0.05 : 0.005);
  return `${(digits === 1 ? pctFormatter1 : pctFormatter2).format(cleaned)}%`;
}

function fmtRatio(n) {
  return `${ratioFormatter4.format(Number(n || 0))}x`;
}

function KpiCard({ title, infoTitle, infoContent, infoAriaLabel, footer, children }) {
  return (
    <Card className="relative flex flex-col justify-between p-4 shadow-xs">
      <div>
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium uppercase tracking-wider text-slate-400">
            {title}
          </span>
          <InfoPopover
            title={infoTitle || title}
            content={infoContent}
            ariaLabel={infoAriaLabel || `Información de ${title}`}
          />
        </div>
        <div className="mt-2.5">{children}</div>
      </div>

      {footer && (
        <div className="mt-3 pt-3 border-t border-slate-800/80 flex items-center justify-between text-xs text-slate-400">
          <div className="flex items-center gap-2.5 flex-wrap">{footer}</div>
        </div>
      )}
    </Card>
  );
}

function HistoryKpiCards({
  stats = {},
  selectedAsset = 'USDT',
  fiat = 'VES',
  orders = [],
  fmtUsdt = (n) => String(n),
  fmtFiat = (n) => String(n),
  fmtRate = (n) => String(n),
}) {
  // Contrato universal de métricas memorizado para evitar re-computación en cada render/scroll
  const m = useMemo(() => normalizeKpiMetrics(stats, orders), [stats, orders]);

  // Umbral dinámico para evitar truncar ganancias/inventarios pequeños en BTC/ETH
  const isHighPrecisionAsset = ['BTC', 'ETH'].includes(selectedAsset);
  const cryptoEps = isHighPrecisionAsset ? 0.0000005 : 0.005;

  const netProfitCryptoClean = cleanZero(m.netProfitCrypto, cryptoEps);
  const isProfit = netProfitCryptoClean > 0;
  const isLoss = netProfitCryptoClean < 0;

  const profitColorClass = isProfit
    ? 'text-emerald-400'
    : isLoss
    ? 'text-rose-400'
    : 'text-white';

  const netProfitFiatClean = cleanZero(m.netProfitFiat);
  const grossProfitCryptoClean = cleanZero(m.grossProfitCrypto, cryptoEps);
  const avgProfitPerOrder =
    m.completedOrdersCount > 0
      ? cleanZero(m.netProfitCrypto / m.completedOrdersCount, cryptoEps)
      : 0;
  const spreadAbsClean = cleanZero(m.spreadAbs, 0.0001);
  const netInventoryClean = cleanZero(m.netInventoryCrypto, cryptoEps);
  const netCashFlowClean = cleanZero(m.netCashFlowFiat);

  const hasCommissions =
    m.totalCommissionsCrypto > cryptoEps || m.bankFeesFiat > 0.005;
  const commissionsPctOfVolume =
    m.totalCryptoVolume > 0 && m.totalCommissionsCrypto > cryptoEps
      ? (m.totalCommissionsCrypto / m.totalCryptoVolume) * 100
      : 0;

  return (
    <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2 lg:grid-cols-3">
      {/* ========================================================
          CARD 1: Ganancia Neta (P&L) - [FILA 1: RESULTADO Y COSTOS]
          ======================================================== */}
      <KpiCard
        title="Ganancia Neta (P&L)"
        infoTitle="Ganancia Neta (P&L)"
        infoContent="Resultado neto del período tras arbitrar el volumen ciclado. Deducidas comisiones bancarias estimadas y costos de plataforma absorbidos en el WAC neto."
        infoAriaLabel="Información de Ganancia Neta"
        footer={
          <>
            {Math.abs(m.grossProfitCrypto - m.netProfitCrypto) > cryptoEps && (
              <>
                <div className="flex items-center gap-1.5">
                  <span className="text-slate-400 text-xs font-normal">Bruta:</span>
                  <span
                    className={`font-mono text-xs tabular-nums font-medium ${
                      grossProfitCryptoClean > 0
                        ? 'text-slate-200'
                        : grossProfitCryptoClean < 0
                        ? 'text-rose-400'
                        : 'text-slate-400'
                    }`}
                  >
                    {grossProfitCryptoClean > 0 ? '+' : ''}
                    {fmtUsdt(grossProfitCryptoClean)} {selectedAsset}
                  </span>
                </div>
                <span className="text-slate-600 select-none">·</span>
              </>
            )}
            <div className="flex items-center gap-1.5">
              <span className="text-slate-400 text-xs font-normal">Promedio/ord:</span>
              <span
                className={`font-mono text-xs tabular-nums font-medium ${
                  m.completedOrdersCount > 0 && avgProfitPerOrder > 0
                    ? 'text-slate-200'
                    : m.completedOrdersCount > 0 && avgProfitPerOrder < 0
                    ? 'text-rose-400'
                    : 'text-slate-400'
                }`}
              >
                {m.completedOrdersCount > 0
                  ? `${avgProfitPerOrder > 0 ? '+' : ''}${fmtUsdt(avgProfitPerOrder)} ${selectedAsset}`
                  : `${fmtUsdt(0)} ${selectedAsset}`}
              </span>
            </div>
          </>
        }
      >
        <div className="flex items-baseline gap-2 flex-wrap">
          <span className={`text-2xl font-bold tracking-tight tabular-nums block ${profitColorClass}`}>
            {isProfit ? '+' : ''}
            {fmtUsdt(netProfitCryptoClean)} {selectedAsset}
          </span>
          <span className="text-xs font-mono tabular-nums text-slate-400 font-medium">
            ({netProfitFiatClean > 0 ? '+' : ''}{fmtFiat(netProfitFiatClean)} {fiat})
          </span>
        </div>

        <div className="mt-1.5 flex items-center gap-2">
          <span className="text-xs text-slate-400">Margen neto:</span>
          {m.matchedCrypto > 0 ? (
            <span
              className={`text-xs font-mono tabular-nums font-medium ${
                m.netMarginPct > 0.005
                  ? 'text-emerald-400'
                  : m.netMarginPct < -0.005
                  ? 'text-rose-400'
                  : 'text-slate-300'
              }`}
            >
              {m.netMarginPct > 0.005 ? '+' : ''}
              {fmtPct(m.netMarginPct)}
            </span>
          ) : (
            <span className="text-xs font-mono text-slate-500 tabular-nums">—</span>
          )}
        </div>
      </KpiCard>

      {/* ========================================================
          CARD 2: Spread Comercial (Bruto) - [FILA 1: RESULTADO Y COSTOS]
          ======================================================== */}
      <KpiCard
        title="Spread Comercial"
        infoTitle="Spread Comercial"
        infoContent="Mide la brecha porcentual y absoluta entre el costo efectivo de reposición en billetera (WAC) y el precio efectivo de liquidación (WAP) antes de comisiones bancarias."
        infoAriaLabel="Información de Spread Comercial"
        footer={
          <>
            {Math.abs(m.spreadPct - m.netMarginPct) > 0.005 && m.matchedCrypto > 0 && (
              <>
                <div className="flex items-center gap-1.5">
                  <span className="text-slate-400 text-xs font-normal">Neto:</span>
                  <span
                    className={`font-mono text-xs tabular-nums font-medium ${
                      m.netMarginPct > 0.005
                        ? 'text-emerald-400'
                        : m.netMarginPct < -0.005
                        ? 'text-rose-400'
                        : 'text-slate-300'
                    }`}
                  >
                    {m.netMarginPct > 0.005 ? '+' : ''}
                    {fmtPct(m.netMarginPct)}
                  </span>
                </div>
                <span className="text-slate-600 select-none">·</span>
              </>
            )}
            <div className="flex items-center gap-1.5">
              <span className="text-slate-400 text-xs font-normal">Ratio V/C:</span>
              <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
                {m.wacBuy > 0 && m.wapSell > 0
                  ? fmtRatio(m.wapSell / m.wacBuy)
                  : '—'}
              </span>
            </div>
          </>
        }
      >
        <div className="flex items-baseline gap-2 flex-wrap">
          <span
            className={`text-2xl font-bold tracking-tight tabular-nums block ${
              m.wacBuy > 0 && m.wapSell > 0
                ? m.spreadPct > 0.005
                  ? 'text-emerald-400'
                  : m.spreadPct < -0.005
                  ? 'text-rose-400'
                  : 'text-white'
                : 'text-slate-400'
            }`}
          >
            {m.wacBuy > 0 && m.wapSell > 0
              ? `${m.spreadPct > 0.005 ? '+' : ''}${fmtPct(m.spreadPct)}`
              : '—'}
          </span>
          <span className="text-xs font-mono tabular-nums text-slate-400 font-medium">
            ({m.wacBuy > 0 && m.wapSell > 0
              ? `${spreadAbsClean > 0 ? '+' : ''}${fmtRate(spreadAbsClean)} ${fiat}`
              : `— ${fiat}`})
          </span>
        </div>

        <div className="mt-1.5 flex items-center gap-2 text-xs">
          <div className="flex items-center gap-1.5 text-emerald-400/90">
            <ArrowDownRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">WAC:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {m.wacBuy > 0 ? fmtRate(m.wacBuy) : '—'}
            </span>
          </div>
          <span className="text-slate-600 select-none">·</span>
          <div className="flex items-center gap-1.5 text-rose-400/90">
            <ArrowUpRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">WAP:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {m.wapSell > 0 ? fmtRate(m.wapSell) : '—'}
            </span>
          </div>
        </div>
      </KpiCard>

      {/* ========================================================
          CARD 3: Comisiones Totales - [FILA 1: RESULTADO Y COSTOS]
          ======================================================== */}
      <KpiCard
        title="Comisiones Totales"
        infoTitle="Comisiones Totales"
        infoContent="Costo operativo consolidado deducido del período. Suma los fees de publicación de Binance P2P más los gastos bancarios estimados por transferencias."
        infoAriaLabel="Información de Comisiones Totales"
        footer={
          <>
            <div className="flex items-center gap-1.5">
              <span className="text-slate-400 text-xs font-normal">% volumen:</span>
              <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
                {fmtPct(commissionsPctOfVolume)}
              </span>
            </div>
            {m.completedOrdersCount > 0 && (
              <>
                <span className="text-slate-600 select-none">·</span>
                <div className="flex items-center gap-1.5">
                  <span className="text-slate-400 text-xs font-normal">Promedio/ord:</span>
                  <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
                    {fmtUsdt(Math.abs(m.totalCommissionsCrypto) / m.completedOrdersCount)} {selectedAsset}
                  </span>
                </div>
              </>
            )}
          </>
        }
      >
        <div className="flex items-baseline gap-2 flex-wrap">
          <span className="text-2xl font-bold tracking-tight text-white tabular-nums block">
            {fmtUsdt(Math.abs(m.totalCommissionsCrypto))} {selectedAsset}
          </span>
          <span className="text-xs font-mono tabular-nums text-slate-400 font-medium">
            ({fmtFiat(Math.abs(m.totalCommissionsFiat))} {fiat})
          </span>
        </div>

        <div className="mt-1.5 flex items-center gap-2 text-xs">
          {!hasCommissions ? (
            <span className="text-slate-500">Sin comisiones registradas</span>
          ) : m.bankFeesFiat > 0.005 ? (
            <div className="flex items-center gap-2 text-slate-300">
              <span>
                Binance: <strong className="font-mono tabular-nums text-slate-200">{fmtUsdt(Math.abs(m.binanceCommissionsCrypto))}</strong>
              </span>
              <span className="text-slate-600">·</span>
              <span>
                Bancos: <strong className="font-mono tabular-nums text-slate-200">{fmtFiat(Math.abs(m.bankFeesFiat))} {fiat}</strong>
              </span>
            </div>
          ) : (
            <span className="text-slate-400">
              Origen: <span className="font-mono text-slate-300 font-medium">100% Binance P2P</span>
            </span>
          )}
        </div>
      </KpiCard>

      {/* ========================================================
          CARD 4: Volumen Cripto - [FILA 2: TESORERÍA & VOLUMEN]
          ======================================================== */}
      <KpiCard
        title="Volumen Cripto"
        infoTitle="Volumen Cripto & Flujo"
        infoContent="Muestra el volumen efectivamente ciclado (arbitrado entre compras y ventas) y el desbalance neto acumulado en inventario cripto durante el período."
        infoAriaLabel="Información de Volumen Cripto"
        footer={
          <>
            <div className="flex items-center gap-1.5">
              <span className="text-slate-400 text-xs font-normal">Ciclado:</span>
              <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
                {fmtUsdt(m.matchedCrypto)} {selectedAsset}
              </span>
            </div>
            <span className="text-slate-600 select-none">·</span>
            <div className="flex items-center gap-1.5">
              <span className="text-slate-400 text-xs font-normal">Inventario:</span>
              <span
                className={`font-mono text-xs tabular-nums font-medium ${
                  netInventoryClean > 0
                    ? 'text-emerald-400'
                    : netInventoryClean < 0
                    ? 'text-amber-400'
                    : 'text-slate-300'
                }`}
              >
                {netInventoryClean > 0 ? '+' : ''}
                {fmtUsdt(netInventoryClean)} {selectedAsset}
              </span>
            </div>
          </>
        }
      >
        <div className="flex items-baseline gap-2 flex-wrap">
          <span className="text-2xl font-bold tracking-tight text-white tabular-nums block">
            {fmtUsdt(m.totalCryptoVolume)} {selectedAsset}
          </span>
        </div>

        <div className="mt-1.5 flex items-center gap-2 text-xs">
          <div className="flex items-center gap-1.5 text-emerald-400/90">
            <ArrowDownRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">Compras:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {fmtUsdt(m.buyCryptoTotal)}
            </span>
          </div>
          <span className="text-slate-600 select-none">·</span>
          <div className="flex items-center gap-1.5 text-rose-400/90">
            <ArrowUpRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">Ventas:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {fmtUsdt(m.sellCryptoTotal)}
            </span>
          </div>
        </div>
      </KpiCard>

      {/* ========================================================
          CARD 5: Flujo de Caja Fiat - [FILA 2: TESORERÍA & VOLUMEN]
          ======================================================== */}
      <KpiCard
        title={`Flujo de Caja (${fiat})`}
        infoTitle={`Flujo de Caja (${fiat})`}
        infoContent="Muestra el balance neto de liquidez en moneda local (entradas por ventas menos salidas por compras) y la rotación bancaria bruta total movilizada."
        infoAriaLabel="Información de Flujo de Caja"
        footer={
          <div className="flex items-center gap-1.5">
            <span className="text-slate-400 text-xs font-normal">Flujo neto:</span>
            <span
              className={`font-mono text-xs tabular-nums font-medium ${
                netCashFlowClean > 0
                  ? 'text-emerald-400'
                  : netCashFlowClean < 0
                  ? 'text-rose-400'
                  : 'text-slate-300'
              }`}
            >
              {netCashFlowClean > 0 ? '+' : ''}
              {fmtFiat(netCashFlowClean)} {fiat}
            </span>
          </div>
        }
      >
        <div className="flex items-baseline gap-2 flex-wrap">
          <span className="text-2xl font-bold tracking-tight text-white tabular-nums block">
            {fmtFiat(m.totalFiatVolume)} {fiat}
          </span>
        </div>

        {/* Entradas (verde, dinero entrando al banco) vs Salidas (rojo, dinero saliendo del banco) */}
        <div className="mt-1.5 flex items-center gap-2 text-xs">
          <div className="flex items-center gap-1.5 text-emerald-400/90">
            <ArrowDownRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">Entradas:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {fmtFiat(m.sellFiatTotal)}
            </span>
          </div>
          <span className="text-slate-600 select-none">·</span>
          <div className="flex items-center gap-1.5 text-rose-400/90">
            <ArrowUpRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">Salidas:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {fmtFiat(m.buyFiatTotal)}
            </span>
          </div>
        </div>
      </KpiCard>

      {/* ========================================================
          CARD 6: Órdenes & Operativa - [FILA 2: TESORERÍA & VOLUMEN]
          ======================================================== */}
      <KpiCard
        title="Órdenes & Operativa"
        infoTitle="Órdenes & Operativa"
        infoContent="Resumen de transacciones del período: órdenes completadas, tasa de efectividad comercial, compras vs ventas ejecutadas y ticket promedio por orden."
        infoAriaLabel="Información de Órdenes y Operativa"
        footer={
          <>
            <div className="flex items-center gap-1.5">
              <span className="text-slate-400 text-xs font-normal">Efectividad:</span>
              {m.totalOrdersCount > 0 && m.completionRatePct != null ? (
                <span
                  className={`font-mono text-xs tabular-nums font-medium ${
                    m.completionRatePct >= 95
                      ? 'text-emerald-400'
                      : m.completionRatePct >= 80
                      ? 'text-amber-400'
                      : 'text-rose-400'
                  }`}
                >
                  {fmtPct(m.completionRatePct, 1)}
                </span>
              ) : (
                <span className="font-mono text-xs tabular-nums font-medium text-slate-500">
                  —
                </span>
              )}
              {m.cancelledOrdersCount > 0 && (
                <span className="text-rose-400/90 text-xs font-mono tabular-nums">
                  ({m.cancelledOrdersCount} canc.)
                </span>
              )}
            </div>
            {m.avgTicketCrypto > 0 && (
              <>
                <span className="text-slate-600 select-none">·</span>
                <div className="flex items-center gap-1.5">
                  <span className="text-slate-400 text-xs font-normal">Ticket:</span>
                  <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
                    {fmtUsdt(m.avgTicketCrypto)} {selectedAsset}
                  </span>
                </div>
              </>
            )}
          </>
        }
      >
        <div className="flex items-baseline gap-2 flex-wrap">
          <span className="text-2xl font-bold tracking-tight text-white tabular-nums block">
            {m.completedOrdersCount}{' '}
            <span className="text-xs font-sans font-normal text-slate-400">
              {m.completedOrdersCount === 1 ? 'completada' : 'completadas'}
            </span>
          </span>
          <span className="text-xs font-mono tabular-nums text-slate-400 font-medium">
            ({m.totalOrdersCount} {m.totalOrdersCount === 1 ? 'total' : 'totales'})
          </span>
        </div>

        <div className="mt-1.5 flex items-center gap-2 text-xs">
          <div className="flex items-center gap-1.5 text-emerald-400/90">
            <ArrowDownRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">Compras:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {m.buyOrdersCount}
            </span>
          </div>
          <span className="text-slate-600 select-none">·</span>
          <div className="flex items-center gap-1.5 text-rose-400/90">
            <ArrowUpRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 text-xs font-normal">Ventas:</span>
            <span className="font-mono text-xs tabular-nums font-medium text-slate-200">
              {m.sellOrdersCount}
            </span>
          </div>
        </div>
      </KpiCard>
    </div>
  );
}

export default memo(HistoryKpiCards);

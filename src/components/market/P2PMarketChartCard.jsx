import React, { useState, memo } from 'react';
import { RefreshCw, SlidersHorizontal, ArrowDownRight, ArrowUpRight, AlertCircle, ShieldCheck, Columns, LineChart, Table2 } from 'lucide-react';
import { Card, Button, Badge } from '../ui';
import { useP2PChartGeometry } from '../../hooks/useP2PChartGeometry';
import MarketFiltersPopover from './MarketFiltersPopover';
import MarketDepthChart from './MarketDepthChart';
import MarketOrderBookView from './MarketOrderBookView';
import { fmtRate } from '../../utils/formatters';

function P2PMarketChartCard({
  marketBoard = {},
  onOpenSettings,
  asset = 'USDT',
  fiat = 'VES',
  myAds = [],
}) {
  const [showFiltersPanel, setShowFiltersPanel] = useState(false);
  // Modo de visualización: 'SPLIT' (Dividida simultánea), 'CHART' (Solo Gráfica), 'ORDER_BOOK' (Solo Pizarra)
  const [viewMode, setViewMode] = useState('SPLIT');

  // Extraer estado y funciones de la única fuente de verdad (marketBoard)
  const {
    marketData,
    marketLoading = false,
    marketError = null,
    isLive = true,
    fetchMarketStats,
    selectedAsset = asset || 'USDT',
    updateAsset,
    selectedBank = 'ALL',
    updateBank,
    binancePayMethods = [],
    amountFilter = '',
    onlyMerchants = false,
    updateMerchants,
    priceMode = 'BEST',
    resetFilters,
    hasActiveFilters = false,
    filtersSummary = 'Todo el mercado',
    filterSideAds = { buy: [], sell: [] },
    filteredStats = {},
  } = marketBoard;

  const currentAsset = selectedAsset || asset || 'USDT';

  // Geometría y serie temporal del gráfico
  const { historySeries, chartGeometry } = useP2PChartGeometry({
    marketData,
    filteredStats,
    filterKey: `${selectedBank}_${amountFilter}_${onlyMerchants}_${priceMode}_${fiat}_${currentAsset}`,
    dimensions: {
      width: 580,
      height: 200,
      padLeft: 14,
      padRight: 62,
      padY: 20,
    },
  });

  const hasSpread = filteredStats?.spreadPct != null && filteredStats?.spreadAbs != null;
  const spreadPct = Number(filteredStats?.spreadPct || 0);
  const spreadAbs = Number(filteredStats?.spreadAbs || 0);

  const spreadVariant = !hasSpread
    ? 'default'
    : spreadPct > 0.05
    ? 'success'
    : spreadPct < -0.05
    ? 'danger'
    : 'warning';
  const hasAds = Boolean(filterSideAds?.buy?.length || filterSideAds?.sell?.length);

  return (
    <Card className="relative flex flex-col justify-between p-4 w-full">
      {/* Backdrop transparente para cerrar el popover al hacer clic fuera */}
      {showFiltersPanel && (
        <div
          className="fixed inset-0 z-20"
          onClick={() => setShowFiltersPanel(false)}
        />
      )}

      {/* 1. Cabecera Desktop-First con Filtros Rápidos y Selector de Modo */}
      <div className="flex flex-wrap items-center justify-between gap-3 relative z-10 pb-3 border-b border-slate-800/80">
        <div className="min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="text-xs font-bold uppercase tracking-wider text-slate-300">
              Mercado P2P ({currentAsset}/{fiat})
            </span>
            <span
              className={`text-[11px] px-2 py-0.5 rounded-md border truncate max-w-[200px] ${
                hasActiveFilters
                  ? 'border-amber-500/30 bg-amber-500/10 text-amber-300 font-medium'
                  : 'border-slate-800 bg-slate-900/60 text-slate-400'
              }`}
              title={filtersSummary}
            >
              {filtersSummary}
            </span>
          </div>
        </div>

        {/* Acciones: Filtros Rápidos + Segmented Control de Modo + Popover Filtros + Refresh */}
        <div className="flex items-center gap-2 flex-wrap">
          {/* Quick Filter: Solo Verificados */}
          {updateMerchants && (
            <button
              type="button"
              onClick={() => updateMerchants(!onlyMerchants)}
              className={`inline-flex h-8 items-center gap-1.5 rounded-xl px-2.5 text-xs font-medium border transition-all cursor-pointer ${
                onlyMerchants
                  ? 'border-amber-500/40 bg-amber-500/15 text-amber-300 shadow-xs'
                  : 'border-slate-800/80 bg-slate-950/70 text-slate-400 hover:text-slate-200 hover:border-slate-700'
              }`}
              title="Filtrar solo comerciantes verificados de Binance"
            >
              <ShieldCheck className={`h-3.5 w-3.5 ${onlyMerchants ? 'text-amber-400' : 'text-slate-500'}`} />
              <span className="hidden sm:inline">Verificados</span>
            </button>
          )}

          {/* Selector de Modo de Pantalla: Dividida | Solo Gráfica | Solo Pizarra */}
          <div className="inline-flex h-8 items-center rounded-xl border border-slate-800/80 bg-slate-950/70 p-1 text-xs">
            <button
              type="button"
              onClick={() => setViewMode('SPLIT')}
              className={`h-6 rounded-lg px-2.5 text-[11px] font-medium transition-colors cursor-pointer flex items-center gap-1 ${
                viewMode === 'SPLIT'
                  ? 'bg-amber-500/15 text-amber-300 border border-amber-500/30 font-semibold shadow-xs'
                  : 'text-slate-400 hover:text-slate-200 border border-transparent'
              }`}
              title="Vista dividida simultánea (Gráfica + Pizarra)"
            >
              <Columns className="h-3 w-3" />
              <span className="hidden md:inline">Dividida</span>
            </button>
            <button
              type="button"
              onClick={() => setViewMode('CHART')}
              className={`h-6 rounded-lg px-2.5 text-[11px] font-medium transition-colors cursor-pointer flex items-center gap-1 ${
                viewMode === 'CHART'
                  ? 'bg-amber-500/15 text-amber-300 border border-amber-500/30 font-semibold shadow-xs'
                  : 'text-slate-400 hover:text-slate-200 border border-transparent'
              }`}
              title="Ver solo gráfica de profundidad y evolución temporal"
            >
              <LineChart className="h-3 w-3" />
              <span className="hidden md:inline">Gráfica</span>
            </button>
            <button
              type="button"
              onClick={() => setViewMode('ORDER_BOOK')}
              className={`h-6 rounded-lg px-2.5 text-[11px] font-medium transition-colors cursor-pointer flex items-center gap-1 ${
                viewMode === 'ORDER_BOOK'
                  ? 'bg-amber-500/15 text-amber-300 border border-amber-500/30 font-semibold shadow-xs'
                  : 'text-slate-400 hover:text-slate-200 border border-transparent'
              }`}
              title="Ver solo libro de órdenes / pizarra completa"
            >
              <Table2 className="h-3 w-3" />
              <span className="hidden md:inline">Pizarra</span>
            </button>
          </div>

          <Button
            type="button"
            variant={showFiltersPanel || hasActiveFilters ? 'primary' : 'secondary'}
            size="sm"
            icon={SlidersHorizontal}
            onClick={() => setShowFiltersPanel((prev) => !prev)}
            title="Configurar filtros del mercado"
          >
            <span className="hidden sm:inline">Filtros</span>
            {hasActiveFilters && <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />}
          </Button>

          <Button
            type="button"
            variant="secondary"
            size="icon"
            icon={RefreshCw}
            loading={marketLoading}
            onClick={() => fetchMarketStats && fetchMarketStats({ force: true })}
            title="Actualizar cotizaciones ahora"
          />
        </div>
      </div>

      {/* 2. Popover Flotante de Filtros */}
      {showFiltersPanel && (
        <MarketFiltersPopover
          onClose={() => setShowFiltersPanel(false)}
          fiat={fiat}
          asset={currentAsset}
          marketBoard={marketBoard}
          onOpenSettings={onOpenSettings}
        />
      )}

      {/* 3. Cuerpo Central: Gráfica, Pizarra o Vista Dividida en Paralelo */}
      <div className="my-3 flex-1 min-h-[260px] relative z-10">
        {marketError && !marketData ? (
          <div className="flex flex-col items-center justify-center text-center p-6 rounded-xl border border-slate-800 bg-slate-950/40 gap-2">
            <AlertCircle className="h-5 w-5 text-amber-400" />
            <p className="text-xs text-slate-300 font-medium max-w-md">{marketError}</p>
            <Button
              type="button"
              variant="secondary"
              size="xs"
              onClick={() => fetchMarketStats && fetchMarketStats({ force: true })}
              className="mt-1"
            >
              Reintentar
            </Button>
          </div>
        ) : !marketData && marketLoading ? (
          <div className="flex flex-col items-center justify-center gap-2 py-16 text-xs text-slate-500">
            <RefreshCw className="h-5 w-5 animate-spin text-amber-400" />
            <span>Consultando mercado P2P en vivo...</span>
          </div>
        ) : !hasAds ? (
          <div className="flex flex-col items-center justify-center text-center p-8 rounded-xl border border-slate-800/80 bg-slate-950/40 gap-2">
            <p className="text-xs text-slate-300 font-medium">No hay anuncios que coincidan con los filtros aplicados</p>
            <Button type="button" variant="primary" size="xs" onClick={resetFilters}>
              Ver todo el mercado
            </Button>
          </div>
        ) : viewMode === 'SPLIT' ? (
          /* VISTA DIVIDIDA SIMULTÁNEA: GRÁFICA (IZQ) + PIZARRA (DER) */
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-3.5 items-stretch">
            <div className="lg:col-span-6 flex flex-col justify-between">
              <div className="mb-1.5 flex items-center justify-between px-1">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  Evolución y Profundidad del Spread
                </span>
                <span className="text-[10px] font-mono text-slate-500">
                  {historySeries?.length || 0} ticks registrados
                </span>
              </div>
              <div className="flex-1">
                <MarketDepthChart
                  chartGeometry={chartGeometry}
                  historySeries={historySeries}
                  fiat={fiat}
                  fmtRate={fmtRate}
                  isLive={isLive}
                />
              </div>
            </div>
            <div className="lg:col-span-6 flex flex-col justify-between">
              <div className="mb-1.5 flex items-center justify-between px-1">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                  Libro de Órdenes en Vivo
                </span>
                <span className="text-[10px] font-mono text-slate-500">Top 10 por lado</span>
              </div>
              <div className="flex-1">
                <MarketOrderBookView filterSideAds={filterSideAds} myAds={myAds} asset={currentAsset} />
              </div>
            </div>
          </div>
        ) : viewMode === 'CHART' && chartGeometry ? (
          /* SOLO GRÁFICA A PANTALLA COMPLETA */
          <div className="space-y-2">
            <div className="flex items-center justify-between px-1">
              <span className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                Evolución Temporal del Spread P2P ({currentAsset}/{fiat})
              </span>
              <span className="text-xs font-mono text-slate-500">
                {historySeries?.length || 0} ticks acumulados en la sesión
              </span>
            </div>
            <MarketDepthChart
              chartGeometry={chartGeometry}
              historySeries={historySeries}
              fiat={fiat}
              fmtRate={fmtRate}
              isLive={isLive}
            />
          </div>
        ) : viewMode === 'ORDER_BOOK' ? (
          /* SOLO PIZARRA A PANTALLA COMPLETA */
          <div className="space-y-2">
            <div className="flex items-center justify-between px-1">
              <span className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                Pizarra Completa de Anuncios ({currentAsset}/{fiat})
              </span>
              <span className="text-xs font-mono text-slate-500">
                Mejores 10 posiciones de compra y venta
              </span>
            </div>
            <MarketOrderBookView filterSideAds={filterSideAds} myAds={myAds} asset={currentAsset} />
          </div>
        ) : null}
      </div>

      {/* 4. Pie de Tarjeta: Cotizaciones y Spread Comercial */}
      <div className="border-t border-slate-800/80 pt-2.5 flex items-center justify-between gap-2 text-xs tabular-nums flex-wrap relative z-10">
        <div className="flex items-center gap-3">
          <span
            className="inline-flex items-center gap-1 text-emerald-400 font-medium font-mono cursor-help"
            title="Mejor precio en la pestaña 'Comprar' de Binance P2P"
          >
            <ArrowDownRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 font-sans text-[11px]">Compra:</span>
            <span className="font-semibold text-slate-100">{fmtRate(filteredStats?.buy?.activePrice)}</span>
          </span>

          <span className="text-slate-700 select-none">·</span>

          <span
            className="inline-flex items-center gap-1 text-rose-400 font-medium font-mono cursor-help"
            title="Mejor precio en la pestaña 'Vender' de Binance P2P"
          >
            <ArrowUpRight className="h-3.5 w-3.5 shrink-0" />
            <span className="text-slate-400 font-sans text-[11px]">Venta:</span>
            <span className="font-semibold text-slate-100">{fmtRate(filteredStats?.sell?.activePrice)}</span>
          </span>
        </div>

        <Badge
          variant={spreadVariant}
          size="sm"
          dot={hasSpread}
          className="font-mono text-[11px]"
          title={
            hasSpread
              ? `Spread Comercial P2P (Margen Operativo):\n${spreadPct > 0 ? '+' : ''}${spreadPct.toFixed(2)}% (${spreadAbs > 0 ? '+' : ''}${fmtRate(spreadAbs)} ${fiat})\n\nCalculado desde la perspectiva del comerciante (Maker):\n• Venta de USDT (pestaña Comprar): ${fmtRate(filteredStats.buy?.activePrice)} ${fiat}\n• Compra de USDT (pestaña Vender): ${fmtRate(filteredStats.sell?.activePrice)} ${fiat}`
              : 'Sin datos suficientes para calcular el spread'
          }
        >
          {hasSpread ? (
            <>
              <span className="font-semibold">
                {spreadPct > 0 ? '+' : ''}
                {spreadPct.toFixed(2)}%
              </span>
              <span className="opacity-70 font-normal">
                ({spreadAbs > 0 ? '+' : ''}{fmtRate(spreadAbs)} {fiat})
              </span>
            </>
          ) : (
            <span className="opacity-60">—</span>
          )}
        </Badge>
      </div>
    </Card>
  );
}

export default memo(P2PMarketChartCard);


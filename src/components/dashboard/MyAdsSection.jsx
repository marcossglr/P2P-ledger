import React, { useState, memo } from 'react';
import {
  Check,
  Copy,
  Search,
  Eye,
} from 'lucide-react';
import { Button, Input, Badge } from '../ui';
import { useSafeTimeout } from '../../hooks/useSafeTimeout';
import AdDetailsModal from '../modals/AdDetailsModal';

function MyAdsSection({
  ads = [],
  summary = {},
  error = null,
  statusFilter = 'ALL',
  onChangeStatusFilter,
  sideFilter = 'ALL',
  onChangeSideFilter,
  searchQuery = '',
  onChangeSearchQuery,
  onRefreshAds,
  apiConfigured = false,
  onOpenSettings,
  evaluateMyAdOnBoard,
  fmtUsdt,
  fmtFiat,
  fmtRate,
}) {
  const [copiedAdPriceId, setCopiedAdPriceId] = useState(null);
  const [selectedAd, setSelectedAd] = useState(null);
  const { setSafeTimeout } = useSafeTimeout();

  const handleCopySuggestedPrice = (e, advNo, priceVal) => {
    e.stopPropagation();
    if (priceVal == null) return;
    navigator.clipboard?.writeText(Number(priceVal).toFixed(2))?.catch(() => {});
    setCopiedAdPriceId(advNo);
    setSafeTimeout('copy_ad', () => setCopiedAdPriceId(null), 1800);
  };

  return (
    <section className="space-y-4">
      {/* 1. Barra de Herramientas y Filtros (Desktop-first, sin overflow-x-auto) */}
      <div className="flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-slate-800/80 bg-slate-900/60 p-2.5">
        <div className="flex flex-wrap items-center gap-2.5">
          {/* Cápsula de Estado */}
          <div className="inline-flex h-8 items-center gap-1 rounded-xl border border-slate-800/80 bg-slate-950/70 p-1">
            {[
              { id: 'ALL', label: `Todos (${summary.totalCount || 0})` },
              { id: 'ACTIVO', label: `Activos (${summary.activeCount || 0})` },
              { id: 'PAUSADO', label: `Pausados (${summary.pausedCount || 0})` },
            ].map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => onChangeStatusFilter?.(tab.id)}
                className={`inline-flex h-6 items-center rounded-lg px-2.5 text-xs font-medium transition-all cursor-pointer ${
                  statusFilter === tab.id
                    ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          {/* Cápsula de Lado */}
          <div className="inline-flex h-8 items-center gap-1 rounded-xl border border-slate-800/80 bg-slate-950/70 p-1">
            {[
              { id: 'ALL', label: 'Ambos' },
              { id: 'COMPRA', label: 'Compra' },
              { id: 'VENTA', label: 'Venta' },
            ].map((tab) => (
              <button
                key={tab.id}
                type="button"
                onClick={() => onChangeSideFilter?.(tab.id)}
                className={`inline-flex h-6 items-center rounded-lg px-2.5 text-xs font-medium transition-all cursor-pointer ${
                  sideFilter === tab.id
                    ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                    : 'text-slate-400 hover:text-slate-200'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

        </div>

        {/* Buscador a la derecha */}
        <div className="w-64">
          <Input
            size="sm"
            icon={Search}
            value={searchQuery}
            onChange={(e) => onChangeSearchQuery?.(e.target.value)}
            placeholder="Buscar banco, ID o par..."
          />
        </div>
      </div>

      {/* Mensaje de error si falla la API */}
      {error && (
        <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2.5 text-xs text-rose-300 flex items-center justify-between gap-2">
          <span>{error}</span>
          <Button type="button" variant="ghost" size="xs" onClick={onRefreshAds}>
            Reintentar
          </Button>
        </div>
      )}

      {/* 2. Listado / Grid de Anuncios */}
      {!apiConfigured ? (
        <div className="rounded-xl border border-slate-800/80 bg-slate-900/50 p-6 text-center space-y-2.5">
          <p className="text-sm font-semibold text-slate-200">
            Conecta tu API de Comerciante Binance P2P
          </p>
          <p className="text-xs text-slate-400 max-w-md mx-auto">
            Configura tu API Key de solo lectura para monitorear tus anuncios en tiempo real, su posición en pizarra y su rendimiento histórico.
          </p>
          {onOpenSettings && (
            <div className="pt-1">
              <Button type="button" variant="primary" size="sm" onClick={onOpenSettings}>
                Configurar Binance API
              </Button>
            </div>
          )}
        </div>
      ) : ads.length === 0 ? (
        <div className="rounded-xl border border-slate-800/80 bg-slate-900/50 p-6 text-center space-y-1.5">
          <p className="text-xs font-medium text-slate-300">
            {summary.totalCount > 0
              ? 'No hay anuncios que coincidan con los filtros seleccionados.'
              : 'No se encontraron anuncios publicados en tu cuenta de Binance P2P.'}
          </p>
          <p className="text-[11px] text-slate-500">
            {summary.totalCount > 0
              ? 'Prueba cambiar el filtro de estado, lado o limpiar la búsqueda.'
              : 'Cuando publiques un anuncio de compra o venta en Binance, aparecerá aquí con su saldo, posición y métricas.'}
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-3.5">
          {ads.map((ad) => {
            const isBuy = ad.adv_type === 'COMPRA';
            const isOnline = ad.is_active;
            const boardInfo = isOnline && evaluateMyAdOnBoard ? evaluateMyAdOnBoard(ad) : null;
            const stats = ad.stats || {};
            const fillPct = Number(ad.fill_pct || 0);
            const statusVariant =
              ad.status_label === 'ACTIVO'
                ? 'success'
                : ad.status_label === 'PAUSADO'
                ? 'warning'
                : 'neutral';

            return (
              <div
                key={ad.adv_no}
                className={`relative rounded-xl border p-4 transition-all shadow-sm flex flex-col justify-between gap-3 ${
                  isOnline
                    ? isBuy
                      ? 'border-emerald-500/30 bg-slate-900/70 hover:border-emerald-500/50'
                      : 'border-rose-500/30 bg-slate-900/70 hover:border-rose-500/50'
                    : 'border-slate-800/80 bg-slate-900/40 opacity-85 hover:opacity-100'
                }`}
              >
                {/* Fila Superior: Tipo, Par, Tipo de precio, Puesto y Estado */}
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800/80 pb-2.5">
                  <div className="flex items-center gap-2">
                    <Badge variant={isBuy ? 'success' : 'danger'} size="sm">
                      {ad.adv_type} {ad.asset}
                    </Badge>
                    <span className="text-xs font-semibold text-slate-300">/ {ad.fiat_unit}</span>
                    {ad.price_type === 2 && (
                      <Badge variant="info" size="xs">
                        Flotante {Number(ad.price_floating_ratio || 100).toFixed(1)}%
                      </Badge>
                    )}
                  </div>

                  <div className="flex items-center gap-1.5">
                    {boardInfo && (
                      <Badge
                        variant={boardInfo.rank === 1 ? 'warning' : boardInfo.rank <= 5 ? 'success' : 'neutral'}
                        size="xs"
                        title={`Tu anuncio de ${ad.adv_type} se muestra en ${boardInfo.boardLabel} de Binance en el puesto #${boardInfo.rank}`}
                      >
                        {boardInfo.boardLabel}: #{boardInfo.rank}
                      </Badge>
                    )}
                    <Badge variant={statusVariant} dot={isOnline} size="xs">
                      {ad.status_label}
                    </Badge>
                    <span
                      className="text-[10px] text-slate-500 tabular-nums"
                      title={`ID: ${ad.adv_no}`}
                    >
                      #{ad.adv_no ? ad.adv_no.slice(-6) : ''}
                    </span>
                  </div>
                </div>

                {/* Fila Central: Datos Financieros vs Competencia */}
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                  {/* Bloque Izquierdo: Precio, Saldo y Progreso de Consumo */}
                  <div className="rounded-lg border border-slate-800/80 bg-slate-950/50 p-2.5 flex flex-col justify-between gap-2">
                    <div className="flex items-center justify-between">
                      <span className="text-[10px] uppercase font-semibold text-slate-400">
                        Precio
                      </span>
                      <span className="text-sm font-bold text-white tabular-nums">
                        {fmtRate ? fmtRate(ad.price) : ad.price}{' '}
                        <span className="text-[10px] font-normal text-slate-400">{ad.fiat_unit}</span>
                      </span>
                    </div>

                    <div className="border-t border-slate-800/60 pt-1.5 space-y-1.5">
                      <div className="flex items-center justify-between">
                        <span className="text-[10px] uppercase font-semibold text-slate-400">
                          Disponible
                        </span>
                        <span className="text-xs font-bold text-emerald-400 tabular-nums">
                          {fmtUsdt ? fmtUsdt(ad.surplus_amount) : ad.surplus_amount}{' '}
                          <span className="text-[10px] font-normal text-slate-400">
                            / {fmtUsdt ? fmtUsdt(ad.init_amount) : ad.init_amount} {ad.asset}
                          </span>
                        </span>
                      </div>
                      {ad.init_amount > 0 && (
                        <div className="space-y-0.5">
                          <div className="h-1.5 w-full rounded-full bg-slate-800 overflow-hidden">
                            <div
                              className={`h-full rounded-full transition-all ${
                                isBuy ? 'bg-emerald-500/80' : 'bg-rose-500/80'
                              }`}
                              style={{ width: `${Math.min(100, Math.max(0, fillPct))}%` }}
                            />
                          </div>
                          <div className="flex items-center justify-between text-[10px] text-slate-500 tabular-nums">
                            <span>Consumido</span>
                            <span>{fillPct.toFixed(1)}%</span>
                          </div>
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Bloque Derecho: Inteligencia de Competencia en Binance */}
                  <div className="rounded-lg border border-slate-800/80 bg-slate-950/50 p-2.5 flex flex-col justify-between gap-1.5 text-[11px]">
                    {!isOnline ? (
                      <div className="flex items-center justify-center h-full text-slate-500 text-[11px] text-center px-2">
                        Anuncio {ad.status_label.toLowerCase()} (fuera de pizarra pública)
                      </div>
                    ) : boardInfo ? (
                      <>
                        <div className="flex items-center justify-between">
                          <span className="text-slate-400 text-[10px]">
                            Punta #1 ({boardInfo.matchedByBank && ad.trade_methods?.[0] ? ad.trade_methods[0] : 'General'}):
                          </span>
                          <span className="text-xs font-semibold text-white tabular-nums">
                            {fmtRate ? fmtRate(boardInfo.bestBoardPrice) : boardInfo.bestBoardPrice} {ad.fiat_unit}
                          </span>
                        </div>

                        <div className="flex items-center justify-between border-t border-slate-800/60 pt-1">
                          <span className="text-slate-400 text-[10px]">
                            {boardInfo.rank === 1 ? 'Posición:' : 'Volumen delante:'}
                          </span>
                          <span className="text-[10px] text-slate-300 tabular-nums">
                            {boardInfo.rank === 1
                              ? 'Líder en pizarra'
                              : `${fmtUsdt ? fmtUsdt(boardInfo.aheadUsdt) : boardInfo.aheadUsdt} ${ad.asset}`}
                          </span>
                        </div>

                        {boardInfo.rank > 1 && boardInfo.suggestedRank1Price != null && (
                          <div className="flex items-center justify-between pt-1 border-t border-slate-800/60">
                            <span className="text-[10px] text-slate-400">Precio para #1:</span>
                            <button
                              type="button"
                              onClick={(e) =>
                                handleCopySuggestedPrice(e, ad.adv_no, boardInfo.suggestedRank1Price)
                              }
                              className="inline-flex items-center gap-1 rounded-md border border-amber-500/30 bg-amber-500/10 hover:bg-amber-500/20 px-2 py-0.5 text-[10px] font-semibold text-amber-300 tabular-nums cursor-pointer transition-colors"
                              title="Clic para copiar tasa sugerida"
                            >
                              <span>
                                {fmtRate ? fmtRate(boardInfo.suggestedRank1Price) : boardInfo.suggestedRank1Price}
                              </span>
                              {copiedAdPriceId === ad.adv_no ? (
                                <Check className="h-3 w-3 text-emerald-400" />
                              ) : (
                                <Copy className="h-3 w-3 opacity-80" />
                              )}
                            </button>
                          </div>
                        )}
                      </>
                    ) : (
                      <div className="flex items-center justify-center h-full text-slate-500 text-[10px] text-center px-2">
                        Cambia la pizarra a {ad.asset}/{ad.fiat_unit} para comparar competencia
                      </div>
                    )}
                  </div>
                </div>

                {/* Tira de Analítica del Anuncio (Cruce local con binance_orders.adv_no) */}
                <div className="grid grid-cols-3 gap-2 rounded-lg border border-slate-800/70 bg-slate-950/40 px-2.5 py-2 text-[11px]">
                  <div>
                    <span className="text-[10px] text-slate-500 block">Órdenes</span>
                    <span className="font-semibold text-slate-200 tabular-nums">
                      {stats.completed_orders || 0}
                      <span className="text-slate-500 font-normal"> / {stats.total_orders || 0}</span>
                    </span>
                    {stats.in_progress_orders > 0 && (
                      <span className="ml-1.5 text-[10px] text-amber-400 font-semibold">
                        ({stats.in_progress_orders} activas)
                      </span>
                    )}
                  </div>
                  <div>
                    <span className="text-[10px] text-slate-500 block">Volumen Movido</span>
                    <span className="font-semibold text-slate-200 tabular-nums">
                      {fmtUsdt ? fmtUsdt(stats.total_crypto_volume || 0) : stats.total_crypto_volume || 0}{' '}
                      <span className="text-[10px] text-slate-400 font-normal">{ad.asset}</span>
                    </span>
                  </div>
                  <div className="text-right">
                    <span className="text-[10px] text-slate-500 block">Completación</span>
                    <span className="font-semibold text-emerald-400 tabular-nums">
                      {stats.total_orders > 0
                        ? `${Number(stats.completion_rate || 0).toFixed(1)}%`
                        : '-'}
                    </span>
                  </div>
                </div>

                {/* Fila Inferior: Límites, Métodos de Pago y Botón Detalle */}
                <div className="pt-2 border-t border-slate-800/60 flex flex-wrap items-center justify-between gap-2 text-[11px] text-slate-400">
                  <div className="flex flex-wrap items-center gap-3 min-w-0">
                    <span className="tabular-nums text-[10px]">
                      <span className="text-slate-500">Límites: </span>
                      <span className="text-slate-300">
                        {fmtFiat ? fmtFiat(ad.min_fiat) : ad.min_fiat} – {fmtFiat ? fmtFiat(ad.max_fiat) : ad.max_fiat} {ad.fiat_unit}
                      </span>
                    </span>
                    {ad.trade_methods && ad.trade_methods.length > 0 && (
                      <span
                        className="truncate max-w-[200px] text-[10px] text-slate-300"
                        title={ad.trade_methods.join(', ')}
                      >
                        <span className="text-slate-500">Bancos: </span>
                        {ad.trade_methods.join(' · ')}
                      </span>
                    )}
                  </div>

                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    icon={Eye}
                    onClick={() => setSelectedAd(ad)}
                  >
                    Detalle
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Modal de Detalle Completo del Anuncio */}
      <AdDetailsModal
        ad={selectedAd}
        isOpen={Boolean(selectedAd)}
        onClose={() => setSelectedAd(null)}
        boardInfo={selectedAd?.is_active && evaluateMyAdOnBoard ? evaluateMyAdOnBoard(selectedAd) : null}
        fmtUsdt={fmtUsdt}
        fmtFiat={fmtFiat}
        fmtRate={fmtRate}
      />
    </section>
  );
}

export default memo(MyAdsSection);

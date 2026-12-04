import React, { useState, useEffect } from 'react';
import {
  Megaphone,
  Copy,
  Check,
  Clock,
  ShieldCheck,
  MessageSquareText,
  Landmark,
  BarChart3,
  Loader2,
  FileText,
} from 'lucide-react';
import { Modal, Badge, Button } from '../ui';
import { binanceApi } from '../../services/api';
import { getOrderStatusMeta } from '../../utils/orderStatus';

function formatEpochMs(ms) {
  if (!ms || Number(ms) <= 0) return '-';
  const d = new Date(Number(ms));
  if (Number.isNaN(d.getTime())) return '-';
  return d.toLocaleString('es-VE', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function formatIsoDate(iso) {
  if (!iso || iso === '-') return '-';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString('es-VE', {
    day: '2-digit',
    month: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export default function AdDetailsModal({
  ad: initialAd,
  isOpen,
  onClose,
  boardInfo,
  fmtUsdt,
  fmtFiat,
  fmtRate,
}) {
  const [detailAd, setDetailAd] = useState(initialAd);
  const [recentOrders, setRecentOrders] = useState([]);
  const [detailSource, setDetailSource] = useState(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [copiedId, setCopiedId] = useState(false);

  useEffect(() => {
    setDetailAd(initialAd);
    setRecentOrders([]);
    setDetailSource(null);

    if (!isOpen || !initialAd?.adv_no) return;

    let active = true;
    setLoadingDetail(true);

    binanceApi
      .getMyAdDetail(initialAd.adv_no)
      .then((res) => {
        if (!active || !res) return;
        if (res.ad) setDetailAd(res.ad);
        setRecentOrders(Array.isArray(res.recent_orders) ? res.recent_orders : []);
        setDetailSource(res.detail_source || 'CACHE');
      })
      .catch(() => {
        // Mantener datos locales si falla la consulta de detalle
      })
      .finally(() => {
        if (active) setLoadingDetail(false);
      });

    return () => {
      active = false;
    };
  }, [isOpen, initialAd]);

  if (!isOpen || !detailAd) return null;

  const ad = detailAd;
  const isBuy = ad.adv_type === 'COMPRA';
  const stats = ad.stats || {};
  const methods =
    Array.isArray(ad.trade_method_details) && ad.trade_method_details.length > 0
      ? ad.trade_method_details
      : (ad.trade_methods || []).map((name) => ({ name, identifier: name }));

  const handleCopyAdvNo = () => {
    if (!ad.adv_no) return;
    navigator.clipboard?.writeText(String(ad.adv_no))?.catch(() => {});
    setCopiedId(true);
    setTimeout(() => setCopiedId(false), 1600);
  };

  const statusVariant =
    ad.status_label === 'ACTIVO'
      ? 'success'
      : ad.status_label === 'PAUSADO'
      ? 'warning'
      : 'neutral';

  return (
    <Modal
      isOpen={isOpen}
      onClose={onClose}
      maxWidth="max-w-3xl"
      icon={Megaphone}
      iconClassName={
        isBuy
          ? 'bg-emerald-500/15 border-emerald-500/30 text-emerald-400'
          : 'bg-rose-500/15 border-rose-500/30 text-rose-400'
      }
      title={
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-sm font-bold text-white">
            Anuncio {ad.adv_type} {ad.asset} / {ad.fiat_unit}
          </span>
          <Badge variant={statusVariant} dot size="xs">
            {ad.status_label}
          </Badge>
          {ad.price_type === 2 ? (
            <Badge variant="info" size="xs">
              Flotante {Number(ad.price_floating_ratio || 100).toFixed(2)}%
            </Badge>
          ) : (
            <Badge variant="neutral" size="xs">
              Precio Fijo
            </Badge>
          )}
        </div>
      }
      subtitle={`ID Binance: ${ad.adv_no}`}
      headerRight={
        <div className="flex items-center gap-1.5">
          {loadingDetail && (
            <span className="inline-flex items-center gap-1 text-[11px] text-amber-400">
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              Actualizando
            </span>
          )}
          {!loadingDetail && detailSource && (
            <Badge variant={detailSource === 'API' ? 'success' : 'neutral'} size="xs">
              {detailSource === 'API' ? 'En vivo' : 'Caché local'}
            </Badge>
          )}
          <Button
            type="button"
            variant="ghost"
            size="xs"
            onClick={handleCopyAdvNo}
            title="Copiar ID del anuncio"
          >
            {copiedId ? (
              <Check className="h-3.5 w-3.5 text-emerald-400" />
            ) : (
              <Copy className="h-3.5 w-3.5" />
            )}
            <span>{copiedId ? 'Copiado' : 'Copiar ID'}</span>
          </Button>
        </div>
      }
      footer={
        <div className="flex items-center justify-between text-xs text-slate-400">
          <span>
            Última actualización:{' '}
            <strong className="text-slate-300 tabular-nums">
              {ad.adv_update_time > 0 ? formatEpochMs(ad.adv_update_time) : formatIsoDate(ad.updated_at)}
            </strong>
          </span>
          <Button type="button" variant="secondary" size="sm" onClick={onClose}>
            Cerrar
          </Button>
        </div>
      }
    >
      <div className="space-y-4">
        {/* Bloque 1: Parámetros financieros y liquidez */}
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
          <div className="rounded-xl border border-slate-800/80 bg-slate-950/60 p-3">
            <span className="text-[10px] uppercase font-semibold text-slate-400 block">
              Precio Configurado
            </span>
            <span className="text-base font-bold text-white tabular-nums mt-0.5 block">
              {fmtRate ? fmtRate(ad.price) : ad.price}{' '}
              <span className="text-[11px] font-normal text-slate-400">{ad.fiat_unit}</span>
            </span>
            {boardInfo && (
              <span className="text-[10px] text-amber-300 mt-1 block">
                Puesto #{boardInfo.rank} en {boardInfo.boardLabel}
              </span>
            )}
          </div>

          <div className="rounded-xl border border-slate-800/80 bg-slate-950/60 p-3">
            <span className="text-[10px] uppercase font-semibold text-slate-400 block">
              Disponible / Inicial
            </span>
            <span className="text-base font-bold text-emerald-400 tabular-nums mt-0.5 block">
              {fmtUsdt ? fmtUsdt(ad.surplus_amount) : ad.surplus_amount}{' '}
              <span className="text-[11px] font-normal text-slate-400">{ad.asset}</span>
            </span>
            <span className="text-[10px] text-slate-400 tabular-nums mt-1 block">
              De {fmtUsdt ? fmtUsdt(ad.init_amount) : ad.init_amount} {ad.asset} ({Number(ad.fill_pct || 0).toFixed(1)}% usado)
            </span>
          </div>

          <div className="rounded-xl border border-slate-800/80 bg-slate-950/60 p-3">
            <span className="text-[10px] uppercase font-semibold text-slate-400 block">
              Límites por Orden
            </span>
            <span className="text-xs font-bold text-slate-100 tabular-nums mt-1 block">
              {fmtFiat ? fmtFiat(ad.min_fiat) : ad.min_fiat} – {fmtFiat ? fmtFiat(ad.max_fiat) : ad.max_fiat}
            </span>
            <span className="text-[10px] text-slate-400 mt-1 block">
              {ad.fiat_unit} · Límite pago {ad.pay_time_limit || 15} min
            </span>
          </div>

          <div className="rounded-xl border border-slate-800/80 bg-slate-950/60 p-3">
            <span className="text-[10px] uppercase font-semibold text-slate-400 block">
              Categoría y Creación
            </span>
            <span className="text-xs font-bold text-slate-100 uppercase mt-1 block">
              {ad.classify || 'mass'}
            </span>
            <span className="text-[10px] text-slate-400 tabular-nums mt-1 block">
              {formatEpochMs(ad.create_time)}
            </span>
          </div>
        </div>

        {/* Bloque 2: Analítica del anuncio (cruce con binance_orders) */}
        <div className="rounded-xl border border-slate-800/80 bg-slate-950/50 p-3.5 space-y-2.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-bold text-slate-200">
              <BarChart3 className="h-4 w-4 text-amber-400" />
              <span>Rendimiento Histórico del Anuncio (Órdenes Sincronizadas)</span>
            </div>
            {stats.in_progress_orders > 0 && (
              <Badge variant="warning" dot size="xs">
                {stats.in_progress_orders} en curso
              </Badge>
            )}
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5 pt-1">
            <div className="rounded-lg border border-slate-800/70 bg-slate-900/60 p-2.5">
              <span className="text-[10px] text-slate-400 block">Órdenes</span>
              <span className="text-sm font-bold text-white tabular-nums">
                {stats.completed_orders || 0}
                <span className="text-[11px] font-normal text-slate-400">
                  {' '}
                  / {stats.total_orders || 0}
                </span>
              </span>
              <span className="text-[10px] text-slate-500 block">
                Hoy: {stats.today_orders || 0} · Canc: {stats.cancelled_orders || 0}
              </span>
            </div>

            <div className="rounded-lg border border-slate-800/70 bg-slate-900/60 p-2.5">
              <span className="text-[10px] text-slate-400 block">Completación</span>
              <span className="text-sm font-bold text-emerald-400 tabular-nums">
                {Number(stats.completion_rate || 0).toFixed(1)}%
              </span>
              <span className="text-[10px] text-slate-500 block">Tasa efectiva</span>
            </div>

            <div className="rounded-lg border border-slate-800/70 bg-slate-900/60 p-2.5">
              <span className="text-[10px] text-slate-400 block">Volumen Cripto</span>
              <span className="text-sm font-bold text-white tabular-nums">
                {fmtUsdt ? fmtUsdt(stats.total_crypto_volume || 0) : stats.total_crypto_volume || 0}
              </span>
              <span className="text-[10px] text-slate-500 block">{ad.asset}</span>
            </div>

            <div className="rounded-lg border border-slate-800/70 bg-slate-900/60 p-2.5">
              <span className="text-[10px] text-slate-400 block">Volumen Fiat</span>
              <span className="text-sm font-bold text-white tabular-nums">
                {fmtFiat ? fmtFiat(stats.total_fiat_volume || 0) : stats.total_fiat_volume || 0}
              </span>
              <span className="text-[10px] text-slate-500 block">{ad.fiat_unit}</span>
            </div>

            <div className="rounded-lg border border-slate-800/70 bg-slate-900/60 p-2.5">
              <span className="text-[10px] text-slate-400 block">Tasa Prom. Real</span>
              <span className="text-sm font-bold text-amber-300 tabular-nums">
                {stats.avg_unit_price > 0
                  ? fmtRate
                    ? fmtRate(stats.avg_unit_price)
                    : stats.avg_unit_price
                  : '-'}
              </span>
              <span className="text-[10px] text-slate-500 block">
                Fee: {Number(stats.total_commission_usdt || 0).toFixed(2)} {ad.asset}
              </span>
            </div>
          </div>
        </div>

        {/* Bloque 3: Métodos de pago y Requisitos de Contraparte */}
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div className="rounded-xl border border-slate-800/80 bg-slate-950/50 p-3.5 space-y-2">
            <div className="flex items-center gap-2 text-xs font-bold text-slate-200">
              <Landmark className="h-3.5 w-3.5 text-amber-400" />
              <span>Métodos de Pago Vinculados ({methods.length})</span>
            </div>
            {methods.length === 0 ? (
              <p className="text-xs text-slate-500">Sin métodos de pago reportados.</p>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {methods.map((m, idx) => (
                  <Badge key={`${m.identifier || m.name}-${idx}`} variant="neutral" size="sm">
                    <span>{m.name}</span>
                    {m.pay_id && (
                      <span className="text-[10px] text-slate-400 border-l border-slate-700 pl-1.5 tabular-nums">
                        #{String(m.pay_id).slice(-5)}
                      </span>
                    )}
                  </Badge>
                ))}
              </div>
            )}
          </div>

          <div className="rounded-xl border border-slate-800/80 bg-slate-950/50 p-3.5 space-y-2">
            <div className="flex items-center gap-2 text-xs font-bold text-slate-200">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
              <span>Condiciones de Contraparte</span>
            </div>
            <div className="grid grid-cols-3 gap-2 text-xs">
              <div className="rounded-lg border border-slate-800/70 bg-slate-900/50 p-2">
                <span className="text-[10px] text-slate-400 block">KYC</span>
                <span className="font-semibold text-slate-200">
                  {ad.buyer_kyc_limit > 0 ? 'Requerido' : 'Estándar'}
                </span>
              </div>
              <div className="rounded-lg border border-slate-800/70 bg-slate-900/50 p-2">
                <span className="text-[10px] text-slate-400 block">Antigüedad</span>
                <span className="font-semibold text-slate-200 tabular-nums">
                  {ad.buyer_reg_days_limit > 0 ? `≥ ${ad.buyer_reg_days_limit}d` : 'Sin límite'}
                </span>
              </div>
              <div className="rounded-lg border border-slate-800/70 bg-slate-900/50 p-2">
                <span className="text-[10px] text-slate-400 block">Balance BTC</span>
                <span className="font-semibold text-slate-200 tabular-nums">
                  {ad.buyer_btc_position_limit > 0 ? `≥ ${ad.buyer_btc_position_limit}` : 'Sin límite'}
                </span>
              </div>
            </div>
          </div>
        </div>

        {/* Bloque 4: Términos y Respuesta Automática (si están presentes) */}
        {(ad.remarks || ad.auto_reply_msg) && (
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            {ad.remarks && (
              <div className="rounded-xl border border-slate-800/80 bg-slate-950/50 p-3.5 space-y-1.5">
                <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200">
                  <FileText className="h-3.5 w-3.5 text-amber-400" />
                  <span>Términos del Anuncio</span>
                </div>
                <p className="text-xs text-slate-300 whitespace-pre-wrap leading-relaxed max-h-28 overflow-y-auto">
                  {ad.remarks}
                </p>
              </div>
            )}
            {ad.auto_reply_msg && (
              <div className="rounded-xl border border-slate-800/80 bg-slate-950/50 p-3.5 space-y-1.5">
                <div className="flex items-center gap-1.5 text-xs font-bold text-slate-200">
                  <MessageSquareText className="h-3.5 w-3.5 text-sky-400" />
                  <span>Respuesta Automática</span>
                </div>
                <p className="text-xs text-slate-300 whitespace-pre-wrap leading-relaxed max-h-28 overflow-y-auto">
                  {ad.auto_reply_msg}
                </p>
              </div>
            )}
          </div>
        )}

        {/* Bloque 5: Últimas órdenes vinculadas */}
        <div className="rounded-xl border border-slate-800/80 bg-slate-950/50 p-3.5 space-y-2.5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-xs font-bold text-slate-200">
              <Clock className="h-3.5 w-3.5 text-amber-400" />
              <span>Órdenes Recientes de este Anuncio ({recentOrders.length})</span>
            </div>
          </div>

          {recentOrders.length === 0 ? (
            <p className="text-xs text-slate-500 py-2">
              No hay órdenes sincronizadas todavía vinculadas al anuncio #{ad.adv_no.slice(-6)}.
            </p>
          ) : (
            <div className="max-h-56 overflow-y-auto rounded-lg border border-slate-800/70">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 bg-slate-900/95 text-[10px] uppercase text-slate-400 border-b border-slate-800">
                  <tr>
                    <th className="px-2.5 py-2 font-semibold">Fecha</th>
                    <th className="px-2.5 py-2 font-semibold">Contraparte</th>
                    <th className="px-2.5 py-2 font-semibold text-right">Cripto</th>
                    <th className="px-2.5 py-2 font-semibold text-right">Fiat</th>
                    <th className="px-2.5 py-2 font-semibold text-right">Tasa</th>
                    <th className="px-2.5 py-2 font-semibold text-right">Estado</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {recentOrders.map((ord) => {
                    const meta = getOrderStatusMeta(ord.order_status);
                    return (
                      <tr key={ord.order_number} className="hover:bg-slate-900/60 transition-colors">
                        <td className="px-2.5 py-1.5 text-slate-300 tabular-nums whitespace-nowrap">
                          {formatIsoDate(ord.order_date)}
                        </td>
                        <td className="px-2.5 py-1.5 text-slate-200 truncate max-w-[140px]" title={ord.counterparty}>
                          {ord.counterparty}
                        </td>
                        <td className="px-2.5 py-1.5 text-right text-slate-200 tabular-nums whitespace-nowrap">
                          {fmtUsdt ? fmtUsdt(ord.crypto_amount) : ord.crypto_amount} {ord.asset}
                        </td>
                        <td className="px-2.5 py-1.5 text-right text-slate-300 tabular-nums whitespace-nowrap">
                          {fmtFiat ? fmtFiat(ord.fiat_amount) : ord.fiat_amount} {ord.fiat_currency}
                        </td>
                        <td className="px-2.5 py-1.5 text-right text-amber-300 tabular-nums whitespace-nowrap">
                          {fmtRate ? fmtRate(ord.unit_price) : ord.unit_price}
                        </td>
                        <td className="px-2.5 py-1.5 text-right whitespace-nowrap">
                          <Badge variant={meta.badgeVariant || 'neutral'} size="xs">
                            {meta.shortLabel || meta.label}
                          </Badge>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>
    </Modal>
  );
}

import React, { useState, useEffect, useRef, useCallback, useMemo, memo } from 'react';
import {
  ChevronDown,
  ChevronUp,
  RefreshCw,
  Copy,
  Check,
  Clock,
  User,
  Building2,
} from 'lucide-react';
import { Badge, Button } from '../ui';
import OrderDetailsModal from '../modals/OrderDetailsModal';
import { fmtAmount, fmtRate } from '../../utils/formatters';
import { useSafeTimeout } from '../../hooks/useSafeTimeout';
import {
  getOrderStatusMeta,
  isAppealStatus,
  isBuyerPayedStatus,
} from '../../utils/orderStatus';
import { playBuyerPayedSound, playAppealAlertSound } from '../../utils/audioAlerts';

const STORAGE_KEY = 'p2p_active_orders_dock_collapsed';

function getElapsedInfo(order, nowMs) {
  const ts =
    order.create_timestamp > 0
      ? order.create_timestamp
      : order.order_date
      ? new Date(order.order_date).getTime()
      : 0;

  if (!ts || Number.isNaN(ts)) {
    return { label: '—', severity: 'normal' };
  }

  const diffMin = Math.max(0, Math.floor((nowMs - ts) / 60000));
  let label;
  if (diffMin < 1) {
    label = '<1m';
  } else if (diffMin < 60) {
    label = `${diffMin}m`;
  } else {
    const hrs = Math.floor(diffMin / 60);
    const rem = diffMin % 60;
    label = rem > 0 ? `${hrs}h ${rem}m` : `${hrs}h`;
  }

  const severity = diffMin >= 20 ? 'danger' : diffMin >= 12 ? 'warning' : 'normal';
  return { label, severity };
}

const ActiveOrderItem = memo(function ActiveOrderItem({ order, nowMs, onSelect }) {
  const [copied, setCopied] = useState(false);
  const { setSafeTimeout } = useSafeTimeout();

  const isBuy = order.order_type === 'COMPRA';
  const statusMeta = useMemo(
    () => getOrderStatusMeta(order.order_status, order.order_type),
    [order.order_status, order.order_type]
  );
  const isAppeal = isAppealStatus(order.order_status);
  const isBuyerPayed = isBuyerPayedStatus(order.order_status);
  const elapsed = useMemo(() => getElapsedInfo(order, nowMs), [order, nowMs]);

  const handleCopyId = useCallback(
    async (e) => {
      e.stopPropagation();
      try {
        await navigator.clipboard.writeText(order.order_number);
        setCopied(true);
        setSafeTimeout('copy_active_id', () => setCopied(false), 1500);
      } catch {
        // Ignorar si el portapapeles no está disponible
      }
    },
    [order.order_number, setSafeTimeout]
  );

  const handleKeyDown = useCallback(
    (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        onSelect(order);
      }
    },
    [onSelect, order]
  );

  const timerCls =
    elapsed.severity === 'danger'
      ? 'text-rose-300 bg-rose-500/15 border-rose-500/30'
      : elapsed.severity === 'warning'
      ? 'text-amber-300 bg-amber-500/15 border-amber-500/30'
      : 'text-sky-300 bg-sky-500/10 border-sky-500/25';

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={() => onSelect(order)}
      onKeyDown={handleKeyDown}
      title={statusMeta.description}
      className={`group px-3.5 py-2.5 transition-colors hover:bg-slate-800/60 focus:outline-hidden focus:bg-slate-800/70 cursor-pointer border-l-2 ${
        isAppeal
          ? 'border-l-rose-500 bg-rose-500/5'
          : isBuyerPayed
          ? 'border-l-amber-400 bg-amber-500/5'
          : 'border-l-transparent'
      }`}
    >
      {/* Fila 1: Tipo, Estado Binance, ID copiable y tiempo transcurrido */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 min-w-0 flex-wrap">
          <Badge variant={isBuy ? 'success' : 'danger'} size="xs">
            {order.order_type}
          </Badge>
          <Badge
            variant={statusMeta.badgeVariant}
            size="xs"
            className={statusMeta.pulse ? 'animate-pulse' : ''}
            title={statusMeta.description}
          >
            {statusMeta.label}
          </Badge>
          <button
            type="button"
            onClick={handleCopyId}
            title={`Copiar ID completo: ${order.order_number}`}
            className="inline-flex items-center gap-1 rounded px-1 py-0.5 text-[11px] font-mono text-slate-400 hover:bg-slate-800 hover:text-slate-100 transition-colors cursor-pointer"
          >
            <span>#{order.order_number?.slice(-8)}</span>
            {copied ? (
              <Check className="h-3 w-3 text-emerald-400" />
            ) : (
              <Copy className="h-2.5 w-2.5 opacity-50 group-hover:opacity-100" />
            )}
          </button>
        </div>

        <span
          title="Tiempo transcurrido desde la creación de la orden"
          className={`inline-flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[10px] font-semibold tabular-nums shrink-0 ${timerCls}`}
        >
          <Clock className="h-2.5 w-2.5" />
          <span>{elapsed.label}</span>
        </span>
      </div>

      {/* Fila 2: Monto Cripto, Tasa y Total Fiat */}
      <div className="mt-1.5 flex items-baseline justify-between gap-2 tabular-nums">
        <div className="flex items-baseline gap-1.5 min-w-0">
          <span
            className={`text-sm font-bold ${
              isBuy ? 'text-emerald-400' : 'text-rose-400'
            }`}
          >
            {isBuy ? '+' : '-'}
            {fmtAmount(order.crypto_amount, 2)}
          </span>
          <span className="text-[10px] font-medium text-slate-400">{order.asset}</span>
          <span className="text-[11px] text-slate-500">
            @ {fmtRate(order.unit_price, 3)}
          </span>
        </div>

        <div className="text-right shrink-0">
          <span className="text-xs font-semibold text-slate-100">
            {fmtAmount(order.fiat_amount, 2)}
          </span>{' '}
          <span className="text-[10px] text-slate-400">{order.fiat_currency}</span>
        </div>
      </div>

      {/* Fila 3: Contraparte y Método de Pago */}
      <div className="mt-1 flex items-center justify-between gap-3 text-[11px] text-slate-400">
        <div className="flex items-center gap-1 min-w-0 truncate">
          <User className="h-3 w-3 shrink-0 text-slate-500" />
          <span className="truncate font-medium text-slate-300">
            {order.counterparty || 'Contraparte'}
          </span>
        </div>
        <div className="flex items-center gap-1 min-w-0 truncate shrink-0 max-w-[48%]">
          <Building2 className="h-3 w-3 shrink-0 text-slate-500" />
          <span className="truncate">{order.pay_method || '—'}</span>
        </div>
      </div>
    </div>
  );
});

export default function ActiveOrdersFloatingDock({
  orders = [],
  isSyncing = false,
  onTriggerSync,
}) {
  const [isCollapsed, setIsCollapsed] = useState(() => {
    try {
      return localStorage.getItem(STORAGE_KEY) === 'true';
    } catch {
      return false;
    }
  });
  const [selectedOrder, setSelectedOrder] = useState(null);
  const [nowMs, setNowMs] = useState(() => Date.now());
  const prevCountRef = useRef(orders.length);
  const prevStatusMapRef = useRef(new Map());

  // Ordenar estrictamente por fecha de creación descendente (igual que Binance P2P)
  const sortedOrders = useMemo(() => {
    const getTs = (o) =>
      Number(o.create_timestamp || 0) ||
      (o.order_date ? new Date(o.order_date).getTime() || 0 : 0);

    return [...orders].sort((a, b) => {
      const tsDiff = getTs(b) - getTs(a);
      if (tsDiff !== 0) return tsDiff;
      return Number(b.id || 0) - Number(a.id || 0);
    });
  }, [orders]);

  // Actualizar temporizador relativo cada 15 segundos mientras existan órdenes activas
  useEffect(() => {
    if (orders.length === 0) return;
    setNowMs(Date.now());
    const id = setInterval(() => setNowMs(Date.now()), 15000);
    return () => clearInterval(id);
  }, [orders.length]);

  // Expandir y emitir alerta sonora cuando una orden entra en BUYER_PAYED o IN_APPEAL
  useEffect(() => {
    const prevMap = prevStatusMapRef.current;
    const isInitialLoad = prevMap.size === 0;
    let enteredAppeal = false;
    let enteredBuyerPayed = false;

    const nextMap = new Map();
    for (const o of orders) {
      const key = o.order_number || String(o.id);
      const st = String(o.order_status || '').toUpperCase();
      nextMap.set(key, st);
      if (!isInitialLoad) {
        const prevSt = prevMap.get(key);
        if (prevSt && prevSt !== st) {
          if (isAppealStatus(st)) enteredAppeal = true;
          else if (isBuyerPayedStatus(st)) enteredBuyerPayed = true;
        }
      }
    }
    prevStatusMapRef.current = nextMap;

    if (enteredAppeal) {
      playAppealAlertSound();
    } else if (enteredBuyerPayed) {
      playBuyerPayedSound();
    }

    if (orders.length > prevCountRef.current || enteredAppeal || enteredBuyerPayed) {
      setIsCollapsed(false);
      try {
        localStorage.setItem(STORAGE_KEY, 'false');
      } catch {
        // Ignorar errores de almacenamiento
      }
    }
    prevCountRef.current = orders.length;
  }, [orders]);

  // Mantener sincronizada la orden abierta en el modal (o cerrarla si ya salió de IN_PROGRESS)
  useEffect(() => {
    if (!selectedOrder) return;
    const updated = orders.find(
      (o) => o.id === selectedOrder.id || o.order_number === selectedOrder.order_number
    );
    if (updated) {
      setSelectedOrder(updated);
    } else {
      setSelectedOrder(null);
    }
  }, [orders, selectedOrder]);

  const toggleCollapsed = useCallback(() => {
    setIsCollapsed((prev) => {
      const next = !prev;
      try {
        localStorage.setItem(STORAGE_KEY, String(next));
      } catch {
        // Ignorar
      }
      return next;
    });
  }, []);

  const summary = useMemo(() => {
    let buys = 0;
    let sells = 0;
    let appeals = 0;
    let buyerPayed = 0;
    for (const o of orders) {
      if (o.order_type === 'COMPRA') buys += 1;
      else if (o.order_type === 'VENTA') sells += 1;
      if (isAppealStatus(o.order_status)) appeals += 1;
      else if (isBuyerPayedStatus(o.order_status)) buyerPayed += 1;
    }
    return { buys, sells, appeals, buyerPayed };
  }, [orders]);

  const dockTone = summary.appeals > 0 ? 'danger' : summary.buyerPayed > 0 ? 'warning' : 'info';
  const dockBorderCls =
    dockTone === 'danger'
      ? 'border-rose-500/50 hover:border-rose-500/70'
      : dockTone === 'warning'
      ? 'border-amber-500/45 hover:border-amber-500/65'
      : 'border-sky-500/40 hover:border-sky-500/60';
  const dockDotCls =
    dockTone === 'danger'
      ? 'bg-rose-400'
      : dockTone === 'warning'
      ? 'bg-amber-400'
      : 'bg-sky-400';

  if (orders.length === 0) return null;

  return (
    <>
      <aside
        aria-label="Órdenes en proceso"
        className="fixed bottom-4 right-4 z-40 flex flex-col items-end"
      >
        {isCollapsed ? (
          /* Estado Minimizado: Píldora Compacta */
          <div className={`flex items-center overflow-hidden rounded-2xl border bg-slate-900 shadow-2xl shadow-slate-950/80 transition-colors ${dockBorderCls}`}>
            <button
              type="button"
              onClick={toggleCollapsed}
              aria-expanded={false}
              className="flex items-center gap-2 py-2 pl-3.5 pr-2.5 text-xs font-semibold text-slate-100 hover:bg-slate-800/40 hover:text-sky-300 transition-colors cursor-pointer"
              title="Expandir órdenes en proceso"
            >
              <span className="relative flex h-2.5 w-2.5 shrink-0 items-center justify-center">
                <span className={`animate-ping absolute inline-flex h-full w-full rounded-full opacity-70 ${dockDotCls}`} />
                <span className={`relative inline-flex h-2 w-2 rounded-full ${dockDotCls}`} />
              </span>
              <span className="tabular-nums">
                {orders.length} {orders.length === 1 ? 'orden activa' : 'órdenes activas'}
              </span>
              {summary.appeals > 0 && (
                <Badge variant="danger" size="xs" className="tabular-nums">
                  {summary.appeals} apelación
                </Badge>
              )}
              {summary.buyerPayed > 0 && (
                <Badge variant="warning" size="xs" className="tabular-nums">
                  {summary.buyerPayed} pagada{summary.buyerPayed > 1 ? 's' : ''}
                </Badge>
              )}
              {summary.appeals === 0 && summary.buyerPayed === 0 && (summary.buys > 0 || summary.sells > 0) && (
                <span className="hidden sm:inline-flex items-center gap-1 text-[10px] font-medium tabular-nums text-slate-400">
                  {summary.buys > 0 && <span className="text-emerald-400">{summary.buys}C</span>}
                  {summary.buys > 0 && summary.sells > 0 && <span>·</span>}
                  {summary.sells > 0 && <span className="text-rose-400">{summary.sells}V</span>}
                </span>
              )}
              <ChevronUp className="h-3.5 w-3.5 text-slate-400" />
            </button>

            {onTriggerSync && (
              <div className="pr-1.5">
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                  onClick={onTriggerSync}
                  disabled={isSyncing}
                  title="Sincronizar estado ahora"
                  className="px-1.5"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${isSyncing ? 'animate-spin text-sky-400' : ''}`} />
                </Button>
              </div>
            )}
          </div>
        ) : (
          /* Estado Expandido: Panel Flotante Compacto */
          <div className={`w-[390px] max-w-[calc(100vw-2rem)] overflow-hidden rounded-2xl border bg-slate-900 shadow-2xl shadow-slate-950/85 ${dockBorderCls}`}>
            {/* Cabecera del Dock: barra clicable completa para minimizar */}
            <div className="flex items-center border-b border-slate-800/90 bg-slate-950 transition-colors hover:bg-slate-900">
              <button
                type="button"
                onClick={toggleCollapsed}
                aria-expanded={true}
                title="Minimizar panel de órdenes en proceso"
                className="flex flex-1 items-center gap-2 min-w-0 py-2.5 pl-3.5 pr-2 text-left cursor-pointer focus:outline-hidden"
              >
                <span className="relative flex h-2.5 w-2.5 shrink-0 items-center justify-center">
                  <span className={`animate-ping absolute inline-flex h-full w-full rounded-full opacity-70 ${dockDotCls}`} />
                  <span className={`relative inline-flex h-2 w-2 rounded-full ${dockDotCls}`} />
                </span>
                <span className="text-xs font-semibold tracking-tight text-slate-100 truncate">
                  Órdenes Activas
                </span>
                <Badge variant={dockTone} size="xs" className="tabular-nums">
                  {orders.length}
                </Badge>
                {summary.appeals > 0 && (
                  <Badge variant="danger" size="xs" className="tabular-nums">
                    {summary.appeals} APEL.
                  </Badge>
                )}
                {summary.buyerPayed > 0 && (
                  <Badge variant="warning" size="xs" className="tabular-nums">
                    {summary.buyerPayed} PAG.
                  </Badge>
                )}
              </button>

              <div className="flex items-center gap-1 pr-2 shrink-0">
                {onTriggerSync && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    onClick={onTriggerSync}
                    disabled={isSyncing}
                    title="Refrescar órdenes con Binance P2P"
                    className="px-1.5"
                  >
                    <RefreshCw className={`h-3.5 w-3.5 ${isSyncing ? 'animate-spin text-sky-400' : ''}`} />
                  </Button>
                )}
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                  onClick={toggleCollapsed}
                  title="Minimizar panel de órdenes en proceso"
                  className="px-1.5"
                >
                  <ChevronDown className="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>

            {/* Lista de Órdenes Activas */}
            <div className="max-h-[56vh] overflow-y-auto divide-y divide-slate-800/70">
              {sortedOrders.map((order) => (
                <ActiveOrderItem
                  key={order.id || order.order_number}
                  order={order}
                  nowMs={nowMs}
                  onSelect={setSelectedOrder}
                />
              ))}
            </div>
          </div>
        )}
      </aside>

      {/* Modal de Detalles accesible desde cualquier módulo */}
      <OrderDetailsModal
        order={selectedOrder}
        ordersList={sortedOrders}
        onClose={() => setSelectedOrder(null)}
        onSelectOrder={setSelectedOrder}
      />
    </>
  );
}

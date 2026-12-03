/**
 * Catálogo centralizado de estados oficiales de órdenes Binance C2C.
 * Alineado 1:1 con `src-tauri/src/services/order_status.rs`.
 */

export const BINANCE_ORDER_STATUS = Object.freeze({
  PENDING: 'PENDING',
  TRADING: 'TRADING',
  BUYER_PAYED: 'BUYER_PAYED',
  DISTRIBUTING: 'DISTRIBUTING',
  COMPLETED: 'COMPLETED',
  IN_APPEAL: 'IN_APPEAL',
  CANCELLED: 'CANCELLED',
  CANCELLED_BY_SYSTEM: 'CANCELLED_BY_SYSTEM',
  // Alias legacy para DBs/backups previos a la migración
  IN_PROGRESS: 'IN_PROGRESS',
});

export function normalizeOrderStatus(status) {
  return String(status || 'COMPLETED').trim().toUpperCase();
}

export function isCompletedStatus(status) {
  return normalizeOrderStatus(status) === BINANCE_ORDER_STATUS.COMPLETED;
}

export function isCancelledStatus(status) {
  const s = normalizeOrderStatus(status);
  return (
    s === BINANCE_ORDER_STATUS.CANCELLED ||
    s === BINANCE_ORDER_STATUS.CANCELLED_BY_SYSTEM
  );
}

export function isTerminalStatus(status) {
  return isCompletedStatus(status) || isCancelledStatus(status);
}

export function isActiveStatus(status) {
  return !isTerminalStatus(status);
}

export function isAppealStatus(status) {
  return normalizeOrderStatus(status) === BINANCE_ORDER_STATUS.IN_APPEAL;
}

export function isBuyerPayedStatus(status) {
  return normalizeOrderStatus(status) === BINANCE_ORDER_STATUS.BUYER_PAYED;
}

export function requiresUrgentAction(status) {
  const s = normalizeOrderStatus(status);
  return (
    s === BINANCE_ORDER_STATUS.IN_APPEAL ||
    s === BINANCE_ORDER_STATUS.BUYER_PAYED
  );
}

/**
 * Prioridad de ordenamiento para el Dock de órdenes activas (menor = más urgente).
 */
export function getActiveOrderPriority(status) {
  switch (normalizeOrderStatus(status)) {
    case BINANCE_ORDER_STATUS.IN_APPEAL:
      return 0;
    case BINANCE_ORDER_STATUS.BUYER_PAYED:
      return 1;
    case BINANCE_ORDER_STATUS.DISTRIBUTING:
      return 2;
    case BINANCE_ORDER_STATUS.TRADING:
      return 3;
    case BINANCE_ORDER_STATUS.PENDING:
      return 4;
    default:
      return 5;
  }
}

/**
 * Devuelve metadata visual y operativa para renderizar cualquier estado oficial de Binance.
 */
export function getOrderStatusMeta(status, orderType = '') {
  const code = normalizeOrderStatus(status);
  const isBuy = String(orderType).toUpperCase() === 'COMPRA';
  const isSell = String(orderType).toUpperCase() === 'VENTA';

  switch (code) {
    case BINANCE_ORDER_STATUS.COMPLETED:
      return {
        code,
        label: 'COMPLETADA',
        shortLabel: 'Completada',
        description: 'Orden liquidada y completada en Binance.',
        badgeVariant: 'success',
        isActive: false,
        isCancelled: false,
        isCompleted: true,
        pulse: false,
        strikeThrough: false,
      };
    case BINANCE_ORDER_STATUS.CANCELLED:
      return {
        code,
        label: 'CANCELADA',
        shortLabel: 'Cancelada',
        description: 'Cancelada manualmente por una de las partes.',
        badgeVariant: 'neutral',
        isActive: false,
        isCancelled: true,
        isCompleted: false,
        pulse: false,
        strikeThrough: true,
      };
    case BINANCE_ORDER_STATUS.CANCELLED_BY_SYSTEM:
      return {
        code,
        label: 'EXPIRADA',
        shortLabel: 'Expirada (Sistema)',
        description: 'Cancelada automáticamente por Binance al expirar el tiempo.',
        badgeVariant: 'neutral',
        isActive: false,
        isCancelled: true,
        isCompleted: false,
        pulse: false,
        strikeThrough: true,
      };
    case BINANCE_ORDER_STATUS.IN_APPEAL:
      return {
        code,
        label: 'APELACIÓN',
        shortLabel: 'En apelación',
        description: 'Orden en disputa activa · Requiere atención inmediata en Binance.',
        badgeVariant: 'danger',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: true,
        strikeThrough: false,
      };
    case BINANCE_ORDER_STATUS.BUYER_PAYED:
      return {
        code,
        label: isSell ? 'PAGADA · LIBERAR' : 'PAGADA',
        shortLabel: isSell ? 'Pagada · Por liberar' : 'Pagada · Esperando',
        description: isSell
          ? 'El comprador marcó el pago. Verifica tu banco antes de liberar.'
          : isBuy
          ? 'Pago marcado como realizado. Esperando liberación de la contraparte.'
          : 'El comprador marcó la orden como pagada.',
        badgeVariant: 'warning',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: true,
        strikeThrough: false,
      };
    case BINANCE_ORDER_STATUS.DISTRIBUTING:
      return {
        code,
        label: 'LIBERANDO',
        shortLabel: 'Liberando',
        description: 'Binance está procesando la liberación de los fondos cripto.',
        badgeVariant: 'purple',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: true,
        strikeThrough: false,
      };
    case BINANCE_ORDER_STATUS.TRADING:
      return {
        code,
        label: isBuy ? 'POR PAGAR' : 'ESPERANDO PAGO',
        shortLabel: isBuy ? 'Por pagar' : 'Esperando pago',
        description: isBuy
          ? 'Orden abierta esperando que realices y marques el pago.'
          : isSell
          ? 'Orden abierta esperando el pago del comprador.'
          : 'Orden activa en negociación (esperando pago).',
        badgeVariant: 'info',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: false,
        strikeThrough: false,
      };
    case BINANCE_ORDER_STATUS.PENDING:
      return {
        code,
        label: 'PENDIENTE',
        shortLabel: 'Pendiente',
        description: 'Orden creada en estado pendiente inicial.',
        badgeVariant: 'info',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: false,
        strikeThrough: false,
      };
    case BINANCE_ORDER_STATUS.IN_PROGRESS:
      return {
        code,
        label: 'EN PROCESO',
        shortLabel: 'En proceso',
        description: 'Orden activa (sincroniza para obtener el estado exacto de Binance).',
        badgeVariant: 'info',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: false,
        strikeThrough: false,
      };
    default:
      return {
        code,
        label: code.replace(/_/g, ' '),
        shortLabel: code.replace(/_/g, ' '),
        description: `Estado reportado por Binance: ${code}`,
        badgeVariant: 'info',
        isActive: true,
        isCancelled: false,
        isCompleted: false,
        pulse: false,
        strikeThrough: false,
      };
  }
}

/**
 * Compara un filtro de estado de tabla/libro contra el estado real de la orden.
 * Soporta filtros de grupo (`ALL`, `CANCELLED_ALL`, `ACTIVE`) y estados exactos de Binance.
 */
export function matchesOrderStatusFilter(orderStatus, filter) {
  if (!filter || filter === 'ALL') return true;
  const f = normalizeOrderStatus(filter);
  if (f === 'CANCELLED_ALL' || f === 'CANCELLED_GROUP') {
    return isCancelledStatus(orderStatus);
  }
  if (f === 'ACTIVE' || f === 'IN_PROGRESS') {
    return isActiveStatus(orderStatus);
  }
  return normalizeOrderStatus(orderStatus) === f;
}

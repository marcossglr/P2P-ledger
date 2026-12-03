import { describe, it, expect } from 'vitest';
import {
  BINANCE_ORDER_STATUS,
  isActiveStatus,
  isCancelledStatus,
  isCompletedStatus,
  isTerminalStatus,
  getActiveOrderPriority,
  getOrderStatusMeta,
  matchesOrderStatusFilter,
} from '../utils/orderStatus';

describe('orderStatus catalog (Binance C2C)', () => {
  it('classifies terminal, active, completed, and cancelled statuses accurately', () => {
    expect(isCompletedStatus(BINANCE_ORDER_STATUS.COMPLETED)).toBe(true);
    expect(isTerminalStatus(BINANCE_ORDER_STATUS.COMPLETED)).toBe(true);
    expect(isActiveStatus(BINANCE_ORDER_STATUS.COMPLETED)).toBe(false);

    expect(isCancelledStatus(BINANCE_ORDER_STATUS.CANCELLED)).toBe(true);
    expect(isCancelledStatus(BINANCE_ORDER_STATUS.CANCELLED_BY_SYSTEM)).toBe(true);
    expect(isTerminalStatus(BINANCE_ORDER_STATUS.CANCELLED_BY_SYSTEM)).toBe(true);
    expect(isActiveStatus(BINANCE_ORDER_STATUS.CANCELLED_BY_SYSTEM)).toBe(false);

    for (const active of [
      BINANCE_ORDER_STATUS.PENDING,
      BINANCE_ORDER_STATUS.TRADING,
      BINANCE_ORDER_STATUS.BUYER_PAYED,
      BINANCE_ORDER_STATUS.DISTRIBUTING,
      BINANCE_ORDER_STATUS.IN_APPEAL,
      BINANCE_ORDER_STATUS.IN_PROGRESS,
      'FUTURE_BINANCE_STATE',
    ]) {
      expect(isActiveStatus(active)).toBe(true);
      expect(isTerminalStatus(active)).toBe(false);
    }
  });

  it('orders active statuses by operational urgency', () => {
    expect(getActiveOrderPriority('IN_APPEAL')).toBeLessThan(getActiveOrderPriority('BUYER_PAYED'));
    expect(getActiveOrderPriority('BUYER_PAYED')).toBeLessThan(getActiveOrderPriority('DISTRIBUTING'));
    expect(getActiveOrderPriority('DISTRIBUTING')).toBeLessThan(getActiveOrderPriority('TRADING'));
    expect(getActiveOrderPriority('TRADING')).toBeLessThan(getActiveOrderPriority('PENDING'));
  });

  it('provides contextual labels and semantic variants', () => {
    const sellPaid = getOrderStatusMeta('BUYER_PAYED', 'VENTA');
    expect(sellPaid.badgeVariant).toBe('warning');
    expect(sellPaid.label).toContain('LIBERAR');

    const appeal = getOrderStatusMeta('IN_APPEAL', 'COMPRA');
    expect(appeal.badgeVariant).toBe('danger');
    expect(appeal.pulse).toBe(true);

    const expired = getOrderStatusMeta('CANCELLED_BY_SYSTEM', 'VENTA');
    expect(expired.label).toBe('EXPIRADA');
    expect(expired.isCancelled).toBe(true);
  });

  it('supports both group and exact Binance status filters', () => {
    expect(matchesOrderStatusFilter('CANCELLED', 'CANCELLED_ALL')).toBe(true);
    expect(matchesOrderStatusFilter('CANCELLED_BY_SYSTEM', 'CANCELLED_ALL')).toBe(true);
    expect(matchesOrderStatusFilter('COMPLETED', 'CANCELLED_ALL')).toBe(false);
    expect(matchesOrderStatusFilter('CANCELLED_BY_SYSTEM', 'CANCELLED_BY_SYSTEM')).toBe(true);
    expect(matchesOrderStatusFilter('CANCELLED', 'CANCELLED_BY_SYSTEM')).toBe(false);
    expect(matchesOrderStatusFilter('IN_APPEAL', 'ACTIVE')).toBe(true);
    expect(matchesOrderStatusFilter('COMPLETED', 'ALL')).toBe(true);
  });
});

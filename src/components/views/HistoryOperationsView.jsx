import React, { useState, useEffect, useMemo, useCallback } from 'react';
import { ChevronDown, ChevronUp, BookOpen, BarChart3, Users } from 'lucide-react';
import OrderDetailsModal from '../modals/OrderDetailsModal';
import OperationsTable from '../common/OperationsTable';
import {
  OperationsFilterBar,
  HistoryKpiCards,
  DailyPerformanceTable,
  CounterpartiesTable,
  aggregateCounterparties,
  HistoryQuickSummaryBar,
} from '../history';
import { useHistoryOperations } from '../../hooks/useHistoryOperations';
import { exportOrdersToCsv } from '../../utils/operationsMetrics';
import { fmtFiat, fmtUsdt, fmtRate } from '../../utils/formatters';
import { isTerminalStatus, matchesOrderStatusFilter } from '../../utils/orderStatus';

// Referencias estables vacías para preservar React.memo en componentes hijos
const EMPTY_STATS = {};
const EMPTY_ORDERS = [];

export default function HistoryOperationsView({
  isActive = true,
  refreshTrigger,
  onNavigateFormulas,
  selectedAsset = 'USDT',
  onSelectAsset,
  availableAssets = ['USDT'],
  fiatCurrency = 'VES',
  onPairsDetected,
}) {
  const {
    data,
    loading,
    orderType,
    setOrderType,
    orderStatus,
    setOrderStatus,
    activePreset,
    setActivePreset,
    startDate,
    setStartDate,
    endDate,
    setEndDate,
    bankFeePct,
    applyDatePreset,
    handleExportExcel,
  } = useHistoryOperations({
    isActive,
    selectedAsset,
    fiatCurrency,
    refreshTrigger,
    onPairsDetected,
  });

  // Buscador local directo en el Libro Histórico de Operaciones y orden seleccionada con debounce
  const [tableSearch, setTableSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [selectedOrder, setSelectedOrder] = useState(null);

  useEffect(() => {
    const timer = setTimeout(() => {
      setDebouncedSearch(tableSearch);
    }, 180);
    return () => clearTimeout(timer);
  }, [tableSearch]);

  // Paginación y ordenamiento para la tabla de Rendimiento Diario y el Libro Histórico
  const [dailyPage, setDailyPage] = useState(1);
  const [dailyPageSize, setDailyPageSize] = useState(7);
  const [ordersPage, setOrdersPage] = useState(1);
  const [ordersPageSize, setOrdersPageSize] = useState(15);
  const [sortConfig, setSortConfig] = useState({ key: null, direction: null });

  // Control para colapsar/expandir el desglose multi-día
  const [showDailyBreakdown, setShowDailyBreakdown] = useState(true);

  // Sub-pestaña activa en la vista de operaciones: 'analytics' (Rendimiento & Métricas), 'orders' (Libro de Órdenes) o 'counterparties' (Contrapartes)
  const [activeTab, setActiveTab] = useState('analytics');

  // Reiniciar páginas al cambiar filtros, búsqueda de tabla o criterio de orden
  useEffect(() => {
    setDailyPage(1);
    setOrdersPage(1);
  }, [orderType, orderStatus, fiatCurrency, startDate, endDate, debouncedSearch, sortConfig]);

  const stats = data?.analytics || EMPTY_STATS;
  const orders = data?.orders || EMPTY_ORDERS;

  // El Libro de Órdenes muestra exclusivamente órdenes terminales (Completadas, Canceladas y Expiradas);
  // las órdenes activas de Binance (PENDING, TRADING, BUYER_PAYED, DISTRIBUTING, IN_APPEAL) se gestionan en el dock flotante global.
  const closedOrders = useMemo(
    () => orders.filter((o) => isTerminalStatus(o.order_status)),
    [orders]
  );

  const counterparties = useMemo(() => aggregateCounterparties(closedOrders), [closedOrders]);

  const filteredOrders = useMemo(() => {
    const q = debouncedSearch.trim().toLowerCase().replace(/^#/, '');
    return closedOrders.filter((o) => {
      if (orderType !== 'ALL' && o.order_type !== orderType) return false;
      if (!matchesOrderStatusFilter(o.order_status, orderStatus)) return false;
      if (!q) return true;
      const orderNum = String(o.order_number || '').toLowerCase();
      const counterparty = String(o.counterparty || '').toLowerCase();
      const payMethod = String(o.pay_method || '').toLowerCase();
      const fiatAmt = String(o.fiat_amount || '');
      const cryptoAmt = String(o.crypto_amount || '');
      const unitPrice = String(o.unit_price || '');
      return (
        orderNum.includes(q) ||
        counterparty.includes(q) ||
        payMethod.includes(q) ||
        fiatAmt.includes(q) ||
        cryptoAmt.includes(q) ||
        unitPrice.includes(q)
      );
    });
  }, [closedOrders, orderType, orderStatus, debouncedSearch]);

  // Ordenamiento global de todas las operaciones históricas filtradas antes de paginar
  const sortedFilteredOrders = useMemo(() => {
    if (!sortConfig.key || !sortConfig.direction) return filteredOrders;

    const { key, direction } = sortConfig;
    const factor = direction === 'asc' ? 1 : -1;

    return [...filteredOrders].sort((a, b) => {
      const valA = a[key];
      const valB = b[key];

      if (key === 'order_date') {
        const tsA = a.create_timestamp || (valA ? new Date(valA).getTime() : 0);
        const tsB = b.create_timestamp || (valB ? new Date(valB).getTime() : 0);
        return (tsA - tsB) * factor;
      }
      if (['crypto_amount', 'commission_usdt', 'unit_price', 'fiat_amount'].includes(key)) {
        return (Number(valA || 0) - Number(valB || 0)) * factor;
      }
      return String(valA || '').localeCompare(String(valB || '')) * factor;
    });
  }, [filteredOrders, sortConfig]);

  const totalOrdersPages = Math.max(1, Math.ceil(sortedFilteredOrders.length / ordersPageSize));
  const safeOrdersPage = Math.min(ordersPage, totalOrdersPages);
  const paginatedOrders = sortedFilteredOrders.slice(
    (safeOrdersPage - 1) * ordersPageSize,
    safeOrdersPage * ordersPageSize
  );

  const fiat = stats.primary_fiat || fiatCurrency || 'VES';

  // Precisión dinámica según activo (BTC/ETH requieren mayor granularidad)
  const isHighPrecisionAsset = ['BTC', 'ETH'].includes(selectedAsset);
  const cryptoDecimals = isHighPrecisionAsset ? 6 : 2;
  const fmtCrypto = useCallback(
    (n) => fmtUsdt(n, cryptoDecimals),
    [cryptoDecimals]
  );

  const handleSelectDay = (dateStr) => {
    setStartDate(dateStr);
    setEndDate(dateStr);
    setActivePreset('CUSTOM');
  };

  const handleExport = () => {
    const assetTag = selectedAsset || 'ALL';
    const fiatTag = fiat || 'VES';
    const dateRangeTag = startDate && endDate ? `${startDate}_al_${endDate}` : activePreset;
    const filename = `operaciones_p2p_${assetTag}_${fiatTag}_${dateRangeTag}.csv`.toLowerCase();
    exportOrdersToCsv(sortedFilteredOrders, { filename });
  };

  return (
    <div className="space-y-4">
      {/* Barra Flotante Compacta de Filtros Históricos (Cripto, Período, Rango, Moneda Fiat y Exportar) */}
      <OperationsFilterBar
        selectedAsset={selectedAsset}
        onSelectAsset={onSelectAsset}
        availableAssets={data?.available_assets || availableAssets}
        activePreset={activePreset}
        applyDatePreset={applyDatePreset}
        startDate={startDate}
        setStartDate={setStartDate}
        endDate={endDate}
        setEndDate={setEndDate}
        bankFeePct={bankFeePct}
        onNavigateFormulas={onNavigateFormulas}
        onExportExcel={handleExport}
        ordersCount={sortedFilteredOrders.length}
      />

      {/* Selector de Sub-Pestañas: Rendimiento & Métricas vs Libro de Órdenes */}
      <div className="flex items-center justify-between border-b border-slate-800/80 pb-2.5">
        <div className="inline-flex h-8 items-center gap-1 rounded-xl border border-slate-800/80 bg-slate-950/70 p-1">
          <button
            type="button"
            onClick={() => setActiveTab('analytics')}
            className={`inline-flex h-6 items-center gap-1.5 rounded-lg px-3 text-xs font-medium transition-all ${
              activeTab === 'analytics'
                ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <BarChart3 className="h-3.5 w-3.5" />
            <span>Rendimiento & Métricas</span>
          </button>
          <button
            type="button"
            onClick={() => setActiveTab('orders')}
            className={`inline-flex h-6 items-center gap-1.5 rounded-lg px-3 text-xs font-medium transition-all ${
              activeTab === 'orders'
                ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <BookOpen className="h-3.5 w-3.5" />
            <span>Libro de Órdenes</span>
            <span className="ml-1 rounded-md bg-slate-800/80 px-1.5 py-0.2 text-[10px] font-mono tabular-nums text-slate-300">
              {sortedFilteredOrders.length}
            </span>
          </button>
          <button
            type="button"
            onClick={() => setActiveTab('counterparties')}
            className={`inline-flex h-6 items-center gap-1.5 rounded-lg px-3 text-xs font-medium transition-all ${
              activeTab === 'counterparties'
                ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Users className="h-3.5 w-3.5" />
            <span>Contrapartes</span>
            <span className="ml-1 rounded-md bg-slate-800/80 px-1.5 py-0.2 text-[10px] font-mono tabular-nums text-slate-300">
              {counterparties.length}
            </span>
          </button>
        </div>

        {/* Resumen de contexto rápido */}
        <div className="hidden sm:flex items-center gap-2 text-xs text-slate-400">
          <span>Activo:</span>
          <span className="font-semibold text-slate-200">{selectedAsset}</span>
          <span className="text-slate-600">|</span>
          <span>Moneda:</span>
          <span className="font-semibold text-slate-200">{fiat}</span>
        </div>
      </div>

      {/* PESTAÑA 1: LIBRO DE ÓRDENES (AUDITORÍA & OPERATIVA) */}
      {activeTab === 'orders' && (
        <div className="space-y-3">
          {/* Barra Resumen Compacta de 1 Fila (KPIs esenciales del período) */}
          <HistoryQuickSummaryBar
            stats={stats}
            orders={orders}
            selectedAsset={selectedAsset}
            fiat={fiat}
            fmtUsdt={fmtCrypto}
            fmtFiat={fmtFiat}
            fmtRate={fmtRate}
          />

          {/* Libro Histórico de Operaciones P2P a Pantalla Completa */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-4 shadow-xs [contain:content]">
            <OperationsTable
              orders={paginatedOrders}
              selectedOrder={selectedOrder}
              onSelectOrder={setSelectedOrder}
              showFullDate={true}
              loading={loading}
              orderType={orderType}
              onOrderTypeChange={setOrderType}
              orderStatus={orderStatus}
              onOrderStatusChange={setOrderStatus}
              stats={stats}
              ordersCount={closedOrders.length}
              tableSearch={tableSearch}
              onTableSearchChange={setTableSearch}
              onClearSearch={() => setTableSearch('')}
              onFilterCounterparty={(cp) => setTableSearch(cp)}
              sortConfig={sortConfig}
              onSortChange={setSortConfig}
              pagination={{
                totalItems: sortedFilteredOrders.length,
                currentPage: safeOrdersPage,
                pageSize: ordersPageSize,
                onPageChange: setOrdersPage,
                onPageSizeChange: setOrdersPageSize,
                pageSizeOptions: [10, 15, 25, 50, 100],
                itemLabel: 'operaciones históricas',
              }}
              emptyMessage={
                <div className="mx-auto max-w-md space-y-2 py-4">
                  <p className="text-sm font-medium text-slate-300">
                    No se encontraron operaciones registradas en el período seleccionado.
                  </p>
                  <p className="text-xs text-slate-500">
                    Prueba ajustando el rango de fechas, los filtros de tipo/estado o seleccionando el botón &ldquo;Todo el historial&rdquo;.
                  </p>
                </div>
              }
            />
          </div>
        </div>
      )}

      {/* PESTAÑA 2: RENDIMIENTO & MÉTRICAS (ANALÍTICA GERENCIAL) */}
      {activeTab === 'analytics' && (
        <div className="space-y-4">
          {/* Tarjetas de Resumen Acumulado del Período (Componente Modular HistoryKpiCards) */}
          <HistoryKpiCards
            stats={stats}
            selectedAsset={selectedAsset}
            fiat={fiat}
            orders={orders}
            fmtUsdt={fmtCrypto}
            fmtFiat={fmtFiat}
            fmtRate={fmtRate}
          />

          {/* Desglose Diario de Arbitraje a Ancho Completo */}
          {stats.daily_series && stats.daily_series.length > 1 && (
            <div className="space-y-2">
              <div className="flex items-center justify-between px-1">
                <span className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                  Desglose Comparativo Multi-Día ({stats.daily_series.length} jornadas)
                </span>
                <button
                  onClick={() => setShowDailyBreakdown((prev) => !prev)}
                  className="inline-flex items-center gap-1.5 text-xs font-medium text-slate-400 hover:text-slate-200 transition-colors"
                >
                  <span>{showDailyBreakdown ? 'Ocultar desglose' : 'Mostrar desglose'}</span>
                  {showDailyBreakdown ? (
                    <ChevronUp className="h-3.5 w-3.5 text-slate-500" />
                  ) : (
                    <ChevronDown className="h-3.5 w-3.5 text-slate-500" />
                  )}
                </button>
              </div>

              {showDailyBreakdown && (
                <DailyPerformanceTable
                  dailySeries={stats.daily_series}
                  fiat={fiat}
                  startDate={startDate}
                  endDate={endDate}
                  onSelectDate={(dateStr) => {
                    handleSelectDay(dateStr);
                    setActiveTab('orders');
                  }}
                  onResetDates={() => applyDatePreset('ALL')}
                  dailyPage={dailyPage}
                  dailyPageSize={dailyPageSize}
                  onPageChange={setDailyPage}
                  onPageSizeChange={setDailyPageSize}
                  fmtUsdt={fmtUsdt}
                  fmtFiat={fmtFiat}
                  fmtRate={fmtRate}
                />
              )}
            </div>
          )}
        </div>
      )}

      {/* PESTAÑA 3: DIRECTORIO DE CONTRAPARTES */}
      {activeTab === 'counterparties' && (
        <div className="space-y-3">
          <CounterpartiesTable
            counterparties={counterparties}
            selectedAsset={selectedAsset}
            fiat={fiat}
            cryptoDecimals={cryptoDecimals}
            loading={loading}
            onSelectCounterparty={(cpName) => {
              setTableSearch(cpName);
              setActiveTab('orders');
            }}
            fmtUsdt={fmtUsdt}
            fmtFiat={fmtFiat}
          />
        </div>
      )}

      {/* Vista Flotante de Detalles de la Orden Seleccionada */}
      <OrderDetailsModal
        order={selectedOrder}
        ordersList={filteredOrders}
        onClose={() => setSelectedOrder(null)}
        onSelectOrder={(ord) => setSelectedOrder(ord)}
        onFilterCounterparty={(cp) => setTableSearch(cp)}
        bankFeePct={bankFeePct}
        wacBuyPrice={stats.wac_buy_price}
        wapSellPrice={stats.wap_sell_price}
      />
    </div>
  );
}

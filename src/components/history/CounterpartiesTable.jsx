import React, { useState, useMemo, useEffect } from 'react';
import {
  Users,
  Search,
  X,
  ArrowUpDown,
  ArrowUp,
  ArrowDown,
  ArrowUpRight,
} from 'lucide-react';
import { Input, Badge } from '../ui';
import TablePaginator from '../common/TablePaginator';
import { fmtDate } from '../../utils/formatters';
import { isCancelledStatus, isCompletedStatus } from '../../utils/orderStatus';

/**
 * Agrega todas las órdenes del período por contraparte con métricas operativas y de volumen.
 */
export function aggregateCounterparties(orders = []) {
  if (!Array.isArray(orders) || orders.length === 0) return [];

  const map = new Map();
  let totalCompletedFiat = 0;

  for (const order of orders) {
    const rawName = String(order?.counterparty || '').trim();
    if (!rawName) continue;

    let entry = map.get(rawName);
    if (!entry) {
      entry = {
        name: rawName,
        totalCount: 0,
        completedCount: 0,
        buyCount: 0,
        sellCount: 0,
        cancelledCount: 0,
        cryptoVolume: 0,
        fiatVolume: 0,
        buyCryptoVolume: 0,
        sellCryptoVolume: 0,
        lastOrderDate: null,
        lastOrderTs: 0,
      };
      map.set(rawName, entry);
    }

    const status = String(order.order_status || 'COMPLETED').toUpperCase();
    const type = String(order.order_type || '').toUpperCase();
    const cryptoAmt = Number(order.crypto_amount || 0);
    const fiatAmt = Number(order.fiat_amount || 0);
    const ts =
      Number(order.create_timestamp || 0) ||
      (order.order_date ? new Date(order.order_date).getTime() || 0 : 0);

    entry.totalCount += 1;

    if (isCancelledStatus(status)) {
      entry.cancelledCount += 1;
    } else if (isCompletedStatus(status)) {
      entry.completedCount += 1;
      entry.cryptoVolume += cryptoAmt;
      entry.fiatVolume += fiatAmt;
      totalCompletedFiat += fiatAmt;

      if (type === 'COMPRA' || type === 'BUY') {
        entry.buyCount += 1;
        entry.buyCryptoVolume += cryptoAmt;
      } else if (type === 'VENTA' || type === 'SELL') {
        entry.sellCount += 1;
        entry.sellCryptoVolume += cryptoAmt;
      }
    }

    if (ts >= entry.lastOrderTs) {
      entry.lastOrderTs = ts;
      entry.lastOrderDate = order.order_date || entry.lastOrderDate;
    }
  }

  return Array.from(map.values())
    .map((entry) => ({
      ...entry,
      avgTicketCrypto:
        entry.completedCount > 0 ? entry.cryptoVolume / entry.completedCount : 0,
      avgTicketFiat:
        entry.completedCount > 0 ? entry.fiatVolume / entry.completedCount : 0,
      volumeSharePct:
        totalCompletedFiat > 0 ? (entry.fiatVolume / totalCompletedFiat) * 100 : 0,
    }))
    .sort((a, b) => b.fiatVolume - a.fiatVolume || b.completedCount - a.completedCount);
}

const SIDE_FILTERS = [
  { id: 'ALL', label: 'Todas' },
  { id: 'BUY', label: 'En Compras' },
  { id: 'SELL', label: 'En Ventas' },
];

const COLUMNS = [
  { key: 'name', label: 'Contraparte', align: 'left' },
  { key: 'completedCount', label: 'Órdenes', align: 'right' },
  { key: 'cryptoVolume', label: 'Volumen', align: 'right', dynamicAsset: true },
  { key: 'fiatVolume', label: 'Volumen Fiat', align: 'right', dynamicFiat: true },
  { key: 'avgTicketCrypto', label: 'Ticket Promedio', align: 'right' },
  { key: 'lastOrderTs', label: 'Última Operación', align: 'right' },
];

export default function CounterpartiesTable({
  counterparties = [],
  selectedAsset = 'USDT',
  fiat = 'VES',
  cryptoDecimals = 2,
  loading = false,
  onSelectCounterparty,
  fmtUsdt = (n) => String(n),
  fmtFiat = (n) => String(n),
}) {
  const [search, setSearch] = useState('');
  const [sideFilter, setSideFilter] = useState('ALL');
  const [sortConfig, setSortConfig] = useState({ key: 'fiatVolume', direction: 'desc' });
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(15);

  useEffect(() => {
    setPage(1);
  }, [search, sideFilter, sortConfig, counterparties.length]);

  const handleSort = (key) => {
    setSortConfig((prev) => {
      if (prev.key !== key) {
        return { key, direction: key === 'name' ? 'asc' : 'desc' };
      }
      return { key, direction: prev.direction === 'desc' ? 'asc' : 'desc' };
    });
  };

  const filteredAndSorted = useMemo(() => {
    const q = search.trim().toLowerCase();

    const filtered = counterparties.filter((cp) => {
      if (sideFilter === 'BUY' && cp.buyCount === 0) return false;
      if (sideFilter === 'SELL' && cp.sellCount === 0) return false;
      if (q && !cp.name.toLowerCase().includes(q)) return false;
      return true;
    });

    const { key, direction } = sortConfig;
    const factor = direction === 'asc' ? 1 : -1;

    return [...filtered].sort((a, b) => {
      if (key === 'name') {
        return a.name.localeCompare(b.name) * factor;
      }
      return (Number(a[key] || 0) - Number(b[key] || 0)) * factor;
    });
  }, [counterparties, search, sideFilter, sortConfig]);

  const totalPages = Math.max(1, Math.ceil(filteredAndSorted.length / pageSize));
  const safePage = Math.min(page, totalPages);
  const paginated = filteredAndSorted.slice(
    (safePage - 1) * pageSize,
    safePage * pageSize
  );

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-4 shadow-xs [contain:content]">
      {/* Barra superior compacta: título + filtros + buscador */}
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl border border-slate-800 bg-slate-950/70 text-amber-400">
            <Users className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-white">Directorio de Contrapartes</h3>
            <p className="text-xs text-slate-400">
              Haz clic en cualquier contraparte para filtrar sus operaciones en el Libro de Órdenes
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          {/* Cápsula de filtro por lado operativo (Regla de radios concéntricos: h-8 rounded-xl -> h-6 rounded-lg) */}
          <div className="flex h-8 items-center rounded-xl border border-slate-800/80 bg-slate-950/70 p-1 text-xs shadow-xs shrink-0">
            {SIDE_FILTERS.map((tab) => {
              const isActive = sideFilter === tab.id;
              let activeCls = 'bg-slate-800 text-white shadow';
              if (tab.id === 'BUY') activeCls = 'bg-emerald-500/20 text-emerald-300 font-semibold';
              if (tab.id === 'SELL') activeCls = 'bg-rose-500/20 text-rose-300 font-semibold';

              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setSideFilter(tab.id)}
                  className={`flex h-6 items-center rounded-lg px-2.5 font-medium transition-colors cursor-pointer whitespace-nowrap shrink-0 ${
                    isActive ? activeCls : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  {tab.label}
                </button>
              );
            })}
          </div>

          {/* Buscador por nombre de contraparte */}
          <Input
            size="sm"
            icon={Search}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Buscar contraparte..."
            containerClassName="w-56"
            rightElement={
              search ? (
                <button
                  type="button"
                  onClick={() => setSearch('')}
                  className="text-slate-400 hover:text-slate-200 transition-colors cursor-pointer"
                  title="Limpiar búsqueda"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              ) : null
            }
          />
        </div>
      </div>

      {/* Tabla principal de contrapartes */}
      <div className="overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead>
            <tr className="border-b border-slate-800 bg-slate-950/50 text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              <th className="py-2.5 pl-3 pr-2 w-10 font-medium text-slate-500">#</th>
              {COLUMNS.map((col) => {
                const isSorted = sortConfig.key === col.key;
                const label = col.dynamicAsset
                  ? `Volumen ${selectedAsset}`
                  : col.dynamicFiat
                  ? `Volumen ${fiat}`
                  : col.label;

                return (
                  <th
                    key={col.key}
                    className={`py-2.5 px-2 font-medium select-none ${
                      col.align === 'right' ? 'text-right' : 'text-left'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => handleSort(col.key)}
                      title={`Ordenar por ${label}`}
                      className={`group inline-flex items-center gap-1 rounded px-1 py-0.5 text-[11px] font-semibold uppercase tracking-wider transition-colors hover:text-white cursor-pointer ${
                        isSorted ? 'text-amber-300' : 'text-slate-400'
                      }`}
                    >
                      <span>{label}</span>
                      {isSorted ? (
                        sortConfig.direction === 'asc' ? (
                          <ArrowUp className="h-3 w-3 text-amber-400" />
                        ) : (
                          <ArrowDown className="h-3 w-3 text-amber-400" />
                        )
                      ) : (
                        <ArrowUpDown className="h-3 w-3 opacity-35 group-hover:opacity-80" />
                      )}
                    </button>
                  </th>
                );
              })}
              <th className="py-2.5 pl-2 pr-3 w-24 text-right font-medium text-slate-500">
                Acción
              </th>
            </tr>
          </thead>

          <tbody className="divide-y divide-slate-800/60 text-xs">
            {loading && paginated.length === 0 ? (
              Array.from({ length: 6 }).map((_, idx) => (
                <tr key={idx} className="animate-pulse">
                  <td className="py-3 pl-3 pr-2"><div className="h-3 w-4 rounded bg-slate-800" /></td>
                  <td className="py-3 px-2"><div className="h-3.5 w-36 rounded bg-slate-800" /></td>
                  <td className="py-3 px-2"><div className="ml-auto h-3.5 w-20 rounded bg-slate-800" /></td>
                  <td className="py-3 px-2"><div className="ml-auto h-3.5 w-24 rounded bg-slate-800" /></td>
                  <td className="py-3 px-2"><div className="ml-auto h-3.5 w-28 rounded bg-slate-800" /></td>
                  <td className="py-3 px-2"><div className="ml-auto h-3.5 w-24 rounded bg-slate-800" /></td>
                  <td className="py-3 px-2"><div className="ml-auto h-3.5 w-20 rounded bg-slate-800" /></td>
                  <td className="py-3 pl-2 pr-3"><div className="ml-auto h-3.5 w-14 rounded bg-slate-800" /></td>
                </tr>
              ))
            ) : paginated.length > 0 ? (
              paginated.map((cp, idx) => {
                const rank = (safePage - 1) * pageSize + idx + 1;

                return (
                  <tr
                    key={cp.name}
                    onClick={() => onSelectCounterparty && onSelectCounterparty(cp.name)}
                    className="group cursor-pointer hover:bg-slate-800/40 transition-colors"
                    title={`Ver operaciones de ${cp.name} en el Libro de Órdenes`}
                  >
                    <td className="py-2.5 pl-3 pr-2 tabular-nums text-[11px] font-medium text-slate-500">
                      {rank}
                    </td>

                    <td className="py-2.5 px-2">
                      <div className="font-medium text-slate-100 group-hover:text-amber-300 transition-colors">
                        {cp.name}
                      </div>
                      {cp.volumeSharePct >= 0.1 && (
                        <div className="mt-1 flex items-center gap-1.5">
                          <div className="h-1 w-16 overflow-hidden rounded-full bg-slate-800">
                            <div
                              className="h-full rounded-full bg-amber-500/70"
                              style={{ width: `${Math.min(100, cp.volumeSharePct)}%` }}
                            />
                          </div>
                          <span className="text-[10px] text-slate-500 tabular-nums">
                            {cp.volumeSharePct.toFixed(1)}% vol.
                          </span>
                        </div>
                      )}
                    </td>

                    <td className="py-2.5 px-2 text-right tabular-nums">
                      <div className="font-semibold text-white">
                        {cp.completedCount}{' '}
                        <span className="font-normal text-slate-400">
                          {cp.completedCount === 1 ? 'orden' : 'órdenes'}
                        </span>
                      </div>
                      <div className="mt-0.5 flex items-center justify-end gap-1">
                        {cp.buyCount > 0 && (
                          <Badge variant="success" size="xs">
                            {cp.buyCount}C
                          </Badge>
                        )}
                        {cp.sellCount > 0 && (
                          <Badge variant="danger" size="xs">
                            {cp.sellCount}V
                          </Badge>
                        )}
                        {cp.cancelledCount > 0 && (
                          <Badge variant="neutral" size="xs">
                            {cp.cancelledCount} canc.
                          </Badge>
                        )}
                      </div>
                    </td>

                    <td className="py-2.5 px-2 text-right tabular-nums">
                      <span className="font-semibold text-white">
                        {fmtUsdt(cp.cryptoVolume, cryptoDecimals)} {selectedAsset}
                      </span>
                    </td>

                    <td className="py-2.5 px-2 text-right tabular-nums">
                      <span className="font-medium text-slate-200">
                        {fmtFiat(cp.fiatVolume)} {fiat}
                      </span>
                    </td>

                    <td className="py-2.5 px-2 text-right tabular-nums">
                      <span className="block font-medium text-slate-200">
                        {fmtUsdt(cp.avgTicketCrypto, cryptoDecimals)} {selectedAsset}
                      </span>
                      <span className="text-[10px] text-slate-500">
                        ≈ {fmtFiat(cp.avgTicketFiat)} {fiat}
                      </span>
                    </td>

                    <td className="py-2.5 px-2 text-right tabular-nums text-[11px] text-slate-400">
                      {cp.lastOrderDate ? fmtDate(cp.lastOrderDate) : '—'}
                    </td>

                    <td className="py-2.5 pl-2 pr-3 text-right">
                      <span className="inline-flex items-center gap-1 text-[11px] font-medium text-slate-400 group-hover:text-amber-300 transition-colors">
                        <span>Órdenes</span>
                        <ArrowUpRight className="h-3.5 w-3.5" />
                      </span>
                    </td>
                  </tr>
                );
              })
            ) : (
              <tr>
                <td colSpan={8} className="py-8 text-center">
                  <p className="text-sm font-medium text-slate-300">
                    {search || sideFilter !== 'ALL'
                      ? 'No se encontraron contrapartes con los filtros aplicados.'
                      : 'No hay datos de contrapartes para el período seleccionado.'}
                  </p>
                  <p className="mt-1 text-xs text-slate-500">
                    {search || sideFilter !== 'ALL'
                      ? 'Prueba limpiando el buscador o cambiando el filtro de Compras / Ventas.'
                      : 'Ajusta el rango de fechas superior para explorar más contrapartes.'}
                  </p>
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      <TablePaginator
        totalItems={filteredAndSorted.length}
        currentPage={safePage}
        pageSize={pageSize}
        onPageChange={setPage}
        onPageSizeChange={setPageSize}
        pageSizeOptions={[10, 15, 25, 50]}
        itemLabel="contrapartes"
      />
    </div>
  );
}

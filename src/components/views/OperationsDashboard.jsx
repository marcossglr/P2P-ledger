import React, { useState, useMemo, useCallback } from 'react';
import { Activity, Megaphone } from 'lucide-react';
import P2PMarketChartCard from '../market/P2PMarketChartCard';
import MyAdsSection from '../dashboard/MyAdsSection';
import { useP2PMarketBoard } from '../../hooks/useP2PMarketBoard';
import { useOperationsDashboard } from '../../hooks/useOperationsDashboard';
import {
  fmtFiat,
  fmtUsdt,
  fmtRate,
} from '../../utils/operationsMetrics';

// Constantes referenciales vacías para evitar re-renders por props inestables ([])
const EMPTY_ARRAY = [];

export default function OperationsDashboard({
  isActive = true,
  onOpenApiModal,
  apiConfigured,
  refreshTrigger,
  onNavigateHistory,
  onNavigateSettings,
  onManualSync,
  isSyncingBg,
  selectedAsset = 'USDT',
  fiatCurrency = 'VES',
  activeWorkspaceId = 'default',
  onPairsDetected,
}) {
  // Sub-pestaña activa en Mercado: 'market' (Pizarra & Gráfica) o 'ads' (Mis Anuncios)
  const [activeTab, setActiveTab] = useState('market');

  // Hook central de datos del dashboard de hoy
  const {
    data,
  } = useOperationsDashboard({
    isActive,
    selectedAsset,
    fiatCurrency,
    refreshTrigger,
    onPairsDetected,
  });

  const handleNavigateConnections = useCallback(() => {
    if (onNavigateSettings) onNavigateSettings('CONNECTIONS');
  }, [onNavigateSettings]);

  const stats = data?.analytics || {};
  const fiat = stats.primary_fiat || 'VES';
  const cryptoAsset = stats.target_asset || selectedAsset || 'USDT';
  const ads = data?.my_ads || EMPTY_ARRAY;
  const activeAdsCount = ads.filter((a) => a.is_active).length;

  // Hook del Mercado P2P en vivo y evaluación de competencia en pizarra
  const marketBoard = useP2PMarketBoard({
    selectedAsset: cryptoAsset,
    fiatCurrency: fiat,
    workspaceId: activeWorkspaceId,
    refreshTrigger,
  });

  return (
    <div className="space-y-4">
      {/* Selector de Sub-Pestañas: Monitor de Mercado vs Mis Anuncios */}
      <div className="flex items-center justify-between border-b border-slate-800/80 pb-2.5">
        <div className="inline-flex h-8 items-center gap-1 rounded-xl border border-slate-800/80 bg-slate-950/70 p-1">
          <button
            type="button"
            onClick={() => setActiveTab('market')}
            className={`inline-flex h-6 items-center gap-1.5 rounded-lg px-3 text-xs font-medium transition-all ${
              activeTab === 'market'
                ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Activity className="h-3.5 w-3.5" />
            <span>Pizarra & Gráfica</span>
          </button>
          <button
            type="button"
            onClick={() => setActiveTab('ads')}
            className={`inline-flex h-6 items-center gap-1.5 rounded-lg px-3 text-xs font-medium transition-all ${
              activeTab === 'ads'
                ? 'bg-amber-500/20 text-amber-300 font-semibold shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            <Megaphone className="h-3.5 w-3.5" />
            <span>Mis Anuncios</span>
            {ads.length > 0 && (
              <span className={`ml-1 rounded-md px-1.5 py-0.2 text-[10px] font-mono tabular-nums ${
                activeAdsCount > 0
                  ? 'bg-emerald-500/20 text-emerald-300 font-semibold'
                  : 'bg-slate-800/80 text-slate-400'
              }`}>
                {activeAdsCount > 0 ? `${activeAdsCount} activos` : `${ads.length}`}
              </span>
            )}
          </button>
        </div>

        {/* Resumen de contexto rápido */}
        <div className="hidden sm:flex items-center gap-2 text-xs text-slate-400">
          <span>Par:</span>
          <span className="font-semibold text-slate-200">{cryptoAsset}/{fiat}</span>
        </div>
      </div>

      {/* PESTAÑA 1: MONITOR DE MERCADO P2P (Gráfica de profundidad y Pizarra en vivo) */}
      {activeTab === 'market' && (
        <section>
          <P2PMarketChartCard
            marketBoard={marketBoard}
            onOpenSettings={handleNavigateConnections}
            asset={cryptoAsset}
            fiat={fiat}
            myAds={ads}
          />
        </section>
      )}

      {/* PESTAÑA 2: ANUNCIOS ACTIVOS EN BINANCE P2P */}
      {activeTab === 'ads' && (
        <section>
          <MyAdsSection
            ads={ads}
            evaluateMyAdOnBoard={marketBoard.evaluateMyAdOnBoard}
            fmtUsdt={fmtUsdt}
            fmtFiat={fmtFiat}
            fmtRate={fmtRate}
          />
        </section>
      )}
    </div>
  );
}

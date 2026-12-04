import React, { useState, useEffect, useCallback, lazy, Suspense } from 'react';
import {
  Radio,
  History,
  Building2,
  CheckCircle2,
  Loader2,
} from 'lucide-react';
import OperationsDashboard from './components/views/OperationsDashboard';
import AppHeader from './components/layout/AppHeader';
import OnboardingBanner from './components/layout/OnboardingBanner';
import ActiveOrdersFloatingDock from './components/common/ActiveOrdersFloatingDock';
import { useAppLifecycle } from './hooks/useAppLifecycle';
import { useActiveOrders } from './hooks/useActiveOrders';
import { playCompletedTradeSound } from './utils/audioAlerts';
import { binanceApi } from './services/api';

// Carga diferida (code-splitting) de vistas secundarias y modales de configuración
const loadHistoryOperations = () => import('./components/views/HistoryOperationsView');
const loadTreasury = () => import('./components/views/TreasuryView');
const loadSettings = () => import('./components/views/SettingsView');
const loadBinanceApiModal = () => import('./components/modals/BinanceApiModal');
const loadWorkspacesModal = () => import('./components/modals/WorkspacesModal');

const HistoryOperationsView = lazy(loadHistoryOperations);
const TreasuryView = lazy(loadTreasury);
const SettingsView = lazy(loadSettings);
const BinanceApiModal = lazy(loadBinanceApiModal);
const WorkspacesModal = lazy(loadWorkspacesModal);
import { useWorkspaces } from './hooks/useWorkspaces';

function ViewFallback() {
  return (
    <div className="flex h-64 w-full items-center justify-center gap-2 text-slate-500">
      <Loader2 className="h-5 w-5 animate-spin text-amber-500/70" />
      <span className="font-mono text-xs uppercase tracking-wider">Cargando módulo...</span>
    </div>
  );
}

const ROUTE_TO_VIEW = {
  '/': 'HISTORY',
  '/operaciones': 'HISTORY',
  '/history': 'HISTORY',
  '/mercado': 'DASHBOARD',
  '/dashboard': 'DASHBOARD',
  '/treasury': 'TREASURY',
  '/settings': 'SETTINGS',
};

const VIEW_TO_ROUTE = {
  HISTORY: '/operaciones',
  DASHBOARD: '/mercado',
  TREASURY: '/treasury',
  SETTINGS: '/settings',
};

const NAV_ITEMS = [
  { id: 'HISTORY', label: 'Operaciones', icon: History },
  { id: 'DASHBOARD', label: 'Mercado', icon: Radio },
  { id: 'TREASURY', label: 'Tesorería', icon: Building2 },
];

function getViewFromHash() {
  const path = window.location.hash.replace(/^#/, '').toLowerCase() || '/';
  return ROUTE_TO_VIEW[path] || 'HISTORY';
}

export default function App() {
  const [activeView, setActiveViewState] = useState(getViewFromHash);

  useEffect(() => {
    const onHashChange = () => setActiveViewState(getViewFromHash());
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, []);

  const setActiveView = useCallback((view) => {
    const targetRoute = VIEW_TO_ROUTE[view] || '/operaciones';
    const nextView = ROUTE_TO_VIEW[targetRoute] || 'HISTORY';
    setActiveViewState(nextView);
    if (window.location.hash !== `#${targetRoute}`) {
      window.location.hash = targetRoute;
    }
  }, []);

  const [settingsSection, setSettingsSection] = useState('CONNECTIONS');
  const [visitedViews, setVisitedViews] = useState(() => new Set(['HISTORY', activeView]));
  const [isApiModalOpen, setIsApiModalOpen] = useState(false);
  const [isWorkspacesModalOpen, setIsWorkspacesModalOpen] = useState(false);
  const [selectedAsset, setSelectedAsset] = useState(() => {
    return localStorage.getItem('ws_active_user_selected_asset') || localStorage.getItem('user_selected_asset') || 'USDT';
  });
  const [fiatCurrency, setFiatCurrency] = useState(() => {
    return localStorage.getItem('ws_active_user_selected_fiat') || localStorage.getItem('user_selected_fiat') || 'VES';
  });
  const [availableAssets, setAvailableAssets] = useState(['USDT']);
  const [, setAvailableFiats] = useState(['VES']);

  const {
    health,
    checkHealth,
    refreshTrigger,
    setRefreshTrigger,
    isSyncingBg,
    syncError,
    syncToast,
    showToast,
    runIncrementalSync,
    syncIntervalSeconds,
    setSyncIntervalSeconds,
    soundEnabled,
    setSoundEnabled,
    soundNewOrderEnabled,
    setSoundNewOrderEnabled,
    soundCompletedOrderEnabled,
    setSoundCompletedOrderEnabled,
    toastsEnabled,
    setToastsEnabled,
    appTheme,
    setAppTheme,
    timeFormat,
    setTimeFormat,
    timeShowSeconds,
    setTimeShowSeconds,
  } = useAppLifecycle();

  const handleWorkspaceSwitched = useCallback(async (newWorkspaceId) => {
    // Restaurar filtros y monedas según el workspace o recargar estado
    const savedFiat = localStorage.getItem(`ws_${newWorkspaceId}_user_selected_fiat`) || 'VES';
    const savedAsset = localStorage.getItem(`ws_${newWorkspaceId}_user_selected_asset`) || 'USDT';
    setFiatCurrency(savedFiat);
    setSelectedAsset(savedAsset);
    localStorage.setItem('ws_active_user_selected_fiat', savedFiat);
    localStorage.setItem('ws_active_user_selected_asset', savedAsset);
    setRefreshTrigger((prev) => prev + 1);
    await checkHealth();
    binanceApi.triggerPollerWake({ force_reconcile: true, respect_cooldown: false }).catch(() => {});
    showToast('Espacio de trabajo cambiado exitosamente');
  }, [checkHealth, setRefreshTrigger, showToast]);

  const {
    workspaces,
    activeWorkspaceId,
    activeWorkspace,
    isSwitching: isSwitchingWorkspace,
    switchWorkspace,
    createWorkspace,
    updateWorkspace,
    deleteWorkspace,
  } = useWorkspaces({
    onWorkspaceSwitched: handleWorkspaceSwitched,
  });

  // Órdenes activas (IN_PROGRESS) visibles de forma flotante en toda la aplicación
  const { activeOrders } = useActiveOrders({
    refreshTrigger,
    activeWorkspaceId,
    inProgressHint: Number(health?.stored_in_progress_orders || 0),
  });

  useEffect(() => {
    setVisitedViews((prev) => {
      if (prev.has(activeView)) return prev;
      const next = new Set(prev);
      next.add(activeView);
      return next;
    });
  }, [activeView]);

  // Precarga silenciosa en segundo plano (prefetch) de vistas secundarias tras la carga inicial
  useEffect(() => {
    const timer = setTimeout(() => {
      if (typeof window !== 'undefined' && 'requestIdleCallback' in window) {
        window.requestIdleCallback(() => {
          loadHistoryOperations();
          loadTreasury();
          loadSettings();
          loadBinanceApiModal();
          loadWorkspacesModal();
        });
      } else {
        loadHistoryOperations();
        loadTreasury();
        loadSettings();
      }
    }, 1500);
    return () => clearTimeout(timer);
  }, []);

  const openSettings = useCallback((section = 'CONNECTIONS') => {
    setSettingsSection(section);
    setActiveView('SETTINGS');
  }, [setActiveView]);

  // Sincronizador de revelado del Splash Screen nativo:
  // Se oculta la cortina con fade-out cuando la app y los datos iniciales están listos
  useEffect(() => {
    const hideSplash = () => {
      const splash = document.getElementById('native-splash');
      if (splash) {
        splash.style.opacity = '0';
        splash.style.pointerEvents = 'none';
        setTimeout(() => {
          splash.remove();
        }, 300);
      }
    };

    // Dar una fracción de segundo para que el DOM inicial y las fuentes se dibujen
    const timer = setTimeout(hideSplash, 350);
    return () => clearTimeout(timer);
  }, []);

  return (
    <div className={`min-h-screen flex flex-col transition-colors duration-200 ${
      appTheme === 'OLED_BLACK' ? 'bg-black text-slate-100' : 'bg-slate-950 text-slate-100'
    }`}>
      {/* Header Modularizado */}
      <AppHeader
        navItems={NAV_ITEMS}
        activeView={activeView}
        onSelectView={setActiveView}
        health={health}
        syncError={syncError}
        isSyncingBg={isSyncingBg}
        onTriggerSync={() => {
          if (syncError) {
            setIsApiModalOpen(true);
          } else {
            runIncrementalSync(false);
            setRefreshTrigger((prev) => prev + 1);
          }
        }}
        onOpenApiModal={() => setIsApiModalOpen(true)}
        soundEnabled={soundEnabled}
        onToggleSound={() => {
          const next = !soundEnabled;
          setSoundEnabled(next);
          localStorage.setItem('p2p_sound_alerts_enabled', String(next));
          if (next) {
            playCompletedTradeSound();
            showToast('Alertas de audio activadas');
          } else {
            showToast('Alertas de audio silenciadas');
          }
        }}
        onOpenSettings={openSettings}
        timeFormat={timeFormat}
        timeShowSeconds={timeShowSeconds}
        workspaces={workspaces}
        activeWorkspaceId={activeWorkspaceId}
        isSwitchingWorkspace={isSwitchingWorkspace}
        onSwitchWorkspace={switchWorkspace}
        onOpenWorkspacesModal={() => setIsWorkspacesModalOpen(true)}
      />

      {/* Contenido Principal con Keep-Alive */}
      <main className="mx-auto w-full max-w-[1600px] flex-1 px-4 py-5 sm:px-6">
        {/* Banner global de entorno: Onboarding inicial o Alerta/Depuración de Operaciones Demo */}
        <OnboardingBanner
          apiConfigured={health?.binance_api_configured}
          demoCount={Number(health?.stored_demo_orders || 0)}
          storedOrders={Number(health?.stored_orders || 0)}
          onOpenApiModal={() => setIsApiModalOpen(true)}
          onStateChanged={() => {
            checkHealth();
            setRefreshTrigger((prev) => prev + 1);
          }}
        />

        {visitedViews.has('DASHBOARD') && (
          <div className={activeView === 'DASHBOARD' ? 'contents' : 'hidden'}>
            <OperationsDashboard
              isActive={activeView === 'DASHBOARD'}
              onOpenApiModal={() => setIsApiModalOpen(true)}
              apiConfigured={health.binance_api_configured}
              refreshTrigger={refreshTrigger}
              onNavigateHistory={() => setActiveView('HISTORY')}
              onNavigateSettings={(section = 'BANKS') => openSettings(section)}
              onManualSync={() => runIncrementalSync(false)}
              isSyncingBg={isSyncingBg}
              lastSyncedAt={health.last_synced_at}
              selectedAsset={selectedAsset}
              fiatCurrency={fiatCurrency}
              activeWorkspaceId={activeWorkspaceId}
              onPairsDetected={(assets, fiats) => {
                if (assets?.length) setAvailableAssets(assets);
                if (fiats?.length) setAvailableFiats(fiats);
              }}
            />
          </div>
        )}

        {visitedViews.has('HISTORY') && (
          <div className={activeView === 'HISTORY' ? 'contents' : 'hidden'}>
            <Suspense fallback={<ViewFallback />}>
              <HistoryOperationsView
                isActive={activeView === 'HISTORY'}
                refreshTrigger={refreshTrigger}
                onNavigateFormulas={() => openSettings('DOCS')}
                selectedAsset={selectedAsset}
                onSelectAsset={(asset) => {
                  setSelectedAsset(asset);
                  localStorage.setItem(`ws_${activeWorkspaceId}_user_selected_asset`, asset);
                  localStorage.setItem('ws_active_user_selected_asset', asset);
                }}
                availableAssets={availableAssets}
                fiatCurrency={fiatCurrency}
                onPairsDetected={(assets, fiats) => {
                  if (assets?.length) setAvailableAssets(assets);
                  if (fiats?.length) setAvailableFiats(fiats);
                }}
              />
            </Suspense>
          </div>
        )}

        {visitedViews.has('TREASURY') && (
          <div className={activeView === 'TREASURY' ? 'contents' : 'hidden'}>
            <Suspense fallback={<ViewFallback />}>
              <TreasuryView
                isActive={activeView === 'TREASURY'}
                refreshTrigger={refreshTrigger}
                onInventoryChange={() => setRefreshTrigger((prev) => prev + 1)}
              />
            </Suspense>
          </div>
        )}

        {visitedViews.has('SETTINGS') && (
          <div className={activeView === 'SETTINGS' ? 'contents' : 'hidden'}>
            <Suspense fallback={<ViewFallback />}>
              <SettingsView
                initialSection={settingsSection}
                health={health}
                refreshTrigger={refreshTrigger}
                syncIntervalSeconds={syncIntervalSeconds}
                onUpdateSyncInterval={(val) => {
                  setSyncIntervalSeconds(val);
                  localStorage.setItem('binance_sync_interval_seconds', String(val));
                }}
                soundEnabled={soundEnabled}
                onToggleSound={(val) => {
                  setSoundEnabled(val);
                  localStorage.setItem('p2p_sound_alerts_enabled', String(val));
                }}
                soundNewOrderEnabled={soundNewOrderEnabled}
                onToggleSoundNewOrder={(val) => {
                  setSoundNewOrderEnabled(val);
                  localStorage.setItem('p2p_sound_new_order_enabled', String(val));
                }}
                soundCompletedOrderEnabled={soundCompletedOrderEnabled}
                onToggleSoundCompletedOrder={(val) => {
                  setSoundCompletedOrderEnabled(val);
                  localStorage.setItem('p2p_sound_completed_order_enabled', String(val));
                }}
                toastsEnabled={toastsEnabled}
                onToggleToasts={(val) => {
                  setToastsEnabled(val);
                  localStorage.setItem('p2p_toasts_enabled', String(val));
                }}
                appTheme={appTheme}
                onUpdateAppTheme={(val) => {
                  setAppTheme(val);
                  localStorage.setItem('p2p_app_theme', val);
                }}
                timeFormat={timeFormat}
                onUpdateTimeFormat={(val) => {
                  setTimeFormat(val);
                  localStorage.setItem('p2p_time_format', val);
                }}
                timeShowSeconds={timeShowSeconds}
                onToggleTimeShowSeconds={(val) => {
                  setTimeShowSeconds(val);
                  localStorage.setItem('p2p_time_show_seconds', String(val));
                }}
                onSyncComplete={() => {
                  setRefreshTrigger((prev) => prev + 1);
                  checkHealth();
                }}
                onReturnDashboard={() => setActiveView('DASHBOARD')}
                onNavigateTreasury={() => setActiveView('TREASURY')}
              />
            </Suspense>
          </div>
        )}
      </main>

      {/* Dock Flotante Global de Órdenes en Proceso */}
      <ActiveOrdersFloatingDock
        orders={activeOrders}
        isSyncing={isSyncingBg}
        onTriggerSync={
          health.binance_api_configured
            ? () => {
                runIncrementalSync(false);
                setRefreshTrigger((prev) => prev + 1);
              }
            : undefined
        }
      />

      {/* Notificación Toast Flotante (esquina inferior izquierda para no solapar el dock de órdenes activas) */}
      {syncToast && (
        <div className="fixed bottom-5 left-5 z-50 flex items-center gap-2 rounded-xl border border-emerald-500/40 bg-slate-900 px-4 py-2.5 text-xs font-semibold text-emerald-300 shadow-xl shadow-slate-950/80">
          <CheckCircle2 className="h-4 w-4 text-emerald-400 shrink-0" />
          <span>{syncToast}</span>
        </div>
      )}

      {/* Modal de Configuración de API Binance */}
      {isApiModalOpen && (
        <Suspense fallback={null}>
          <BinanceApiModal
            isOpen={isApiModalOpen}
            onClose={() => setIsApiModalOpen(false)}
            apiConfigured={health.binance_api_configured}
            maskedKey={health.masked_api_key}
            onSyncComplete={() => {
              setRefreshTrigger((prev) => prev + 1);
              checkHealth();
            }}
          />
        </Suspense>
      )}

      {/* Modal de Gestión de Perfiles / Workspaces */}
      {isWorkspacesModalOpen && (
        <Suspense fallback={null}>
          <WorkspacesModal
            isOpen={isWorkspacesModalOpen}
            onClose={() => setIsWorkspacesModalOpen(false)}
            workspaces={workspaces}
            activeWorkspaceId={activeWorkspaceId}
            isSwitching={isSwitchingWorkspace}
            onSwitch={async (wsId) => {
              await switchWorkspace(wsId);
              setIsWorkspacesModalOpen(false);
            }}
            onCreate={createWorkspace}
            onUpdate={updateWorkspace}
            onDelete={deleteWorkspace}
          />
        </Suspense>
      )}
    </div>
  );
}

import React, { useState, useEffect } from 'react';
import {
  ArrowLeft,
  CheckCircle2,
  AlertCircle,
  Database,
  SlidersHorizontal,
  Link2,
  Info,
  Palette,
  BadgeInfo,
} from 'lucide-react';
import ConnectionsSection from '../settings/ConnectionsSection';
import DatabaseBackupsSection from '../settings/DatabaseBackupsSection';
import PreferencesSection from '../settings/PreferencesSection';
import SystemDocumentationSection from '../settings/SystemDocumentationSection';
import SystemMaintenanceSection from '../settings/SystemMaintenanceSection';
import AboutSection from '../settings/AboutSection';
import { Button } from '../ui';

const TABS = [
  { id: 'CONNECTIONS', label: 'Conexiones', icon: Link2 },
  { id: 'DATABASE', label: 'Base de Datos y Respaldo', icon: Database },
  { id: 'PREFERENCES', label: 'Preferencias', icon: Palette },
  { id: 'DOCS', label: 'Información y Cálculos', icon: Info },
  { id: 'MAINTENANCE', label: 'Mantenimiento y Diagnóstico', icon: SlidersHorizontal },
  { id: 'ABOUT', label: 'Acerca de', icon: BadgeInfo },
];

function normalizeSection(sec) {
  if (sec === 'DATABASE') return 'DATABASE';
  if (sec === 'PREFERENCES') return 'PREFERENCES';
  if (sec === 'DOCS' || sec === 'FORMULAS' || sec === 'INFO') return 'DOCS';
  if (sec === 'MAINTENANCE') return 'MAINTENANCE';
  if (sec === 'UPDATES' || sec === 'UPDATE' || sec === 'ABOUT') return 'ABOUT';
  return 'CONNECTIONS';
}

export default function SettingsView({
  initialSection = 'CONNECTIONS',
  health = {},
  refreshTrigger = 0,
  preferences = {},
  onUpdatePreference,
  onSyncComplete,
  onReturnDashboard,
  onNavigateTreasury,
}) {
  const [activeSection, setActiveSection] = useState(() => normalizeSection(initialSection));
  const [message, setMessage] = useState(null);
  const [error, setError] = useState(null);

  useEffect(() => {
    if (initialSection) {
      setActiveSection(normalizeSection(initialSection));
    }
  }, [initialSection]);

  const syncIntervalSeconds = preferences.syncIntervalSeconds ?? 60;

  return (
    <div className="mx-auto w-full max-w-6xl">
      <div className="flex flex-col md:flex-row gap-6 items-start">
        {/* Menú de Ajustes Compacto, Vertical y Sticky */}
        <aside className="w-full md:w-56 shrink-0 md:sticky md:top-20 space-y-3">
          <div className="flex items-center justify-between pb-1 px-1">
            <span className="text-xs font-bold uppercase tracking-wider text-slate-400">
              Ajustes
            </span>
            {onReturnDashboard && (
              <Button
                type="button"
                variant="ghost"
                size="xs"
                icon={ArrowLeft}
                onClick={onReturnDashboard}
                title="Volver al panel principal"
                className="text-slate-400 hover:text-amber-300"
              >
                <span>Volver</span>
              </Button>
            )}
          </div>

          <nav aria-label="Menú de ajustes" className="space-y-1">
            {TABS.map((tab) => {
              const Icon = tab.icon;
              const isActive = activeSection === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setActiveSection(tab.id)}
                  className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium transition-all cursor-pointer text-left ${
                    isActive
                      ? 'border border-amber-500/35 bg-amber-500/15 text-amber-300 font-semibold shadow-xs'
                      : 'border border-transparent text-slate-400 hover:border-slate-800 hover:bg-slate-900/80 hover:text-slate-200'
                  }`}
                >
                  <Icon
                    className={`h-4 w-4 shrink-0 transition-colors ${
                      isActive ? 'text-amber-400' : 'text-slate-400'
                    }`}
                  />
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </nav>
        </aside>

        {/* Contenido Principal */}
        <div className="flex-1 min-w-0 w-full space-y-4">
          {error && (
            <div className="flex items-center gap-2 rounded-xl border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-300 animate-fadeIn">
              <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
              <span>{error}</span>
            </div>
          )}

          {message && (
            <div className="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3 text-xs text-emerald-300 animate-fadeIn">
              <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
              <span>{message}</span>
            </div>
          )}

          {activeSection === 'CONNECTIONS' && (
            <ConnectionsSection
              health={health}
              syncIntervalSeconds={syncIntervalSeconds}
              onChangeSyncInterval={(val) => onUpdatePreference?.('syncIntervalSeconds', val)}
              onSyncComplete={onSyncComplete}
              onNavigateTreasury={onNavigateTreasury}
              setMessage={setMessage}
              setError={setError}
            />
          )}

          {activeSection === 'DATABASE' && (
            <DatabaseBackupsSection
              health={health}
              refreshTrigger={refreshTrigger}
              onSyncComplete={onSyncComplete}
              setMessage={setMessage}
              setError={setError}
            />
          )}

          {activeSection === 'PREFERENCES' && (
            <PreferencesSection
              preferences={preferences}
              onUpdatePreference={onUpdatePreference}
            />
          )}

          {activeSection === 'DOCS' && <SystemDocumentationSection />}

          {activeSection === 'MAINTENANCE' && (
            <SystemMaintenanceSection
              health={health}
              syncIntervalSeconds={syncIntervalSeconds}
              onSyncComplete={onSyncComplete}
              setMessage={setMessage}
              setError={setError}
            />
          )}

          {activeSection === 'ABOUT' && <AboutSection />}
        </div>
      </div>
    </div>
  );
}

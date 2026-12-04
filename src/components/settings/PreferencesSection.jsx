import React from 'react';
import {
  Volume2,
  VolumeX,
  Palette,
  Bell,
  Clock,
  Sun,
  Moon,
  Monitor,
} from 'lucide-react';
import { playNewTradeSound, playCompletedTradeSound } from '../../utils/audioAlerts';
import { fmtDateTime } from '../../utils/formatters';
import { Button, Badge, Switch } from '../ui';

const THEME_OPTIONS = [
  {
    id: 'DEEP_SLATE',
    label: 'Oscuro Profundo (Slate/Onyx)',
    description: 'Tono oscuro equilibrado con matices azul pizarra, óptimo para el descanso visual.',
    icon: Moon,
    iconColor: 'text-amber-400',
    activeClass: 'border-amber-500/60 bg-amber-500/10 shadow-xs',
    badgeVariant: 'warning',
    swatches: [
      'bg-slate-950 border border-slate-800',
      'bg-slate-900 border border-slate-700',
      'bg-amber-500',
      'bg-emerald-500',
    ],
  },
  {
    id: 'OLED_BLACK',
    label: 'Negro Puro (OLED / Pitch Black)',
    description: 'Fondo negro absoluto (#000000) que maximiza el contraste de números y ahorra batería.',
    icon: Monitor,
    iconColor: 'text-amber-400',
    activeClass: 'border-amber-500/60 bg-amber-500/10 shadow-xs',
    badgeVariant: 'warning',
    swatches: [
      'bg-black border border-neutral-800',
      'bg-neutral-900 border border-neutral-700',
      'bg-amber-500',
      'bg-emerald-500',
    ],
  },
  {
    id: 'NAVY_MIDNIGHT',
    label: 'Azul Marino Nocturno (Navy)',
    description: 'Atmósfera financiera inspirada en terminales Bloomberg con matices azul ultramarino.',
    icon: Moon,
    iconColor: 'text-sky-400',
    activeClass: 'border-sky-500/60 bg-sky-500/10 shadow-xs',
    badgeVariant: 'info',
    swatches: [
      'bg-[#030712] border border-blue-950',
      'bg-[#0f172a] border border-blue-900',
      'bg-sky-400',
      'bg-emerald-400',
    ],
  },
  {
    id: 'LIGHT_ELEGANT',
    label: 'Luz Natural (Modo Claro)',
    description: 'Fondo claro (#f8fafc) con tarjetas nítidas para trabajar de día o en ambientes iluminados.',
    icon: Sun,
    iconColor: 'text-amber-500',
    activeClass: 'border-amber-500/60 bg-amber-500/10 shadow-xs',
    badgeVariant: 'warning',
    swatches: [
      'bg-slate-50 border border-slate-300',
      'bg-white border border-slate-300',
      'bg-amber-500',
      'bg-emerald-600',
    ],
  },
];

export default function PreferencesSection({ preferences = {}, onUpdatePreference }) {
  const {
    soundEnabled = true,
    soundNewOrderEnabled = true,
    soundCompletedOrderEnabled = true,
    toastsEnabled = true,
    appTheme = 'DEEP_SLATE',
    timeFormat = '24H',
    timeShowSeconds = false,
  } = preferences;

  const setPref = (key, value) => {
    if (onUpdatePreference) onUpdatePreference(key, value);
  };

  return (
    <div className="space-y-4">
      {/* Bloque 1: Alertas Sonoras */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-700/80 bg-slate-800/80 text-amber-400">
              <Volume2 className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-white">Alertas Sonoras y Audio</h3>
              <p className="text-xs text-slate-400">
                Notificaciones audibles sutiles generadas mediante Web Audio API (cero latencia)
              </p>
            </div>
          </div>
          <Button
            type="button"
            variant={soundEnabled ? 'emerald' : 'secondary'}
            size="sm"
            icon={soundEnabled ? Volume2 : VolumeX}
            onClick={() => setPref('soundEnabled', !soundEnabled)}
          >
            <span>{soundEnabled ? 'Sonido Activado' : 'Sonido Silenciado'}</span>
          </Button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5 pt-1">
          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3 flex flex-col justify-between">
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold text-white">Órdenes Nuevas en Proceso</span>
                <Switch
                  size="sm"
                  checked={soundNewOrderEnabled}
                  onChange={(checked) => setPref('soundNewOrderEnabled', checked)}
                  disabled={!soundEnabled}
                />
              </div>
              <p className="text-xs text-slate-400 leading-relaxed">
                Arpegio ascendente suave (D5 ➔ A5) que te avisa al instante cuando un comerciante abre un trade.
              </p>
            </div>
            <div>
              <Button
                type="button"
                variant="secondary"
                size="xs"
                icon={Volume2}
                onClick={() => playNewTradeSound(true)}
              >
                <span>Probar Tono</span>
              </Button>
            </div>
          </div>

          <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 space-y-3 flex flex-col justify-between">
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold text-white">Órdenes Completadas / Liberadas</span>
                <Switch
                  size="sm"
                  checked={soundCompletedOrderEnabled}
                  onChange={(checked) => setPref('soundCompletedOrderEnabled', checked)}
                  disabled={!soundEnabled}
                />
              </div>
              <p className="text-xs text-slate-400 leading-relaxed">
                Doble campana armónica (A5 + E6) que confirma cuando un trade se completa y se acredita el saldo.
              </p>
            </div>
            <div>
              <Button
                type="button"
                variant="secondary"
                size="xs"
                icon={Volume2}
                onClick={() => playCompletedTradeSound(true)}
              >
                <span>Probar Tono</span>
              </Button>
            </div>
          </div>
        </div>
      </div>

      {/* Bloque 2: Apariencia y Tema Visual */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 shadow-sm space-y-4">
        <div className="flex items-center gap-2.5 border-b border-slate-800 pb-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-700/80 bg-slate-800/80 text-amber-400">
            <Palette className="h-4 w-4" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-white">Apariencia y Contraste Visual</h3>
            <p className="text-xs text-slate-400">
              Selecciona la paleta de fondo y descanso visual más cómoda para tus sesiones
            </p>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5 pt-1">
          {THEME_OPTIONS.map((theme) => {
            const Icon = theme.icon;
            const isActive = appTheme === theme.id;
            return (
              <button
                key={theme.id}
                type="button"
                onClick={() => setPref('appTheme', theme.id)}
                className={`flex flex-col items-start rounded-xl border p-4 text-left transition-all cursor-pointer ${
                  isActive
                    ? theme.activeClass
                    : 'border-slate-800 bg-slate-950/70 hover:border-slate-700 hover:bg-slate-900'
                }`}
              >
                <div className="flex items-center justify-between w-full mb-2">
                  <div className="flex items-center gap-2">
                    <Icon className={`h-4 w-4 ${theme.iconColor}`} />
                    <span className="text-xs font-bold text-white">{theme.label}</span>
                  </div>
                  {isActive && (
                    <Badge variant={theme.badgeVariant} size="xs">
                      Activo
                    </Badge>
                  )}
                </div>
                <p className="text-xs text-slate-400 leading-relaxed mb-3">{theme.description}</p>
                <div className="flex items-center gap-1.5 w-full">
                  {theme.swatches.map((swatch, idx) => (
                    <div key={idx} className={`h-4 w-8 rounded ${swatch}`} />
                  ))}
                </div>
              </button>
            );
          })}
        </div>
      </div>

      {/* Bloque 3: Formato de Fecha y Hora */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-700/80 bg-slate-800/80 text-amber-400">
              <Clock className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-white">Formato de Fecha y Hora</h3>
              <p className="text-xs text-slate-400">
                Personaliza cómo se visualiza el reloj y las marcas temporales en toda la aplicación
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 rounded-lg border border-slate-700/70 bg-slate-950/60 px-3 py-1.5 text-xs font-mono text-slate-300">
            <span className="text-slate-400 font-sans text-[11px]">Vista previa:</span>
            <span className="font-semibold text-amber-300">
              {fmtDateTime(new Date(), { timeFormat, showSeconds: timeShowSeconds })}
            </span>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5 pt-1">
          {[
            {
              id: '24H',
              title: 'Formato 24 Horas',
              example: `14:42${timeShowSeconds ? ':00' : ''}`,
              desc: 'Estándar militar/internacional',
            },
            {
              id: '12H',
              title: 'Formato 12 Horas (AM / PM)',
              example: `02:42${timeShowSeconds ? ':00' : ''} PM`,
              desc: 'Estándar tradicional con sufijo de meridiano',
            },
          ].map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => setPref('timeFormat', opt.id)}
              className={`flex flex-col items-start rounded-xl border p-4 text-left transition-all cursor-pointer ${
                timeFormat === opt.id
                  ? 'border-amber-500/60 bg-amber-500/10 shadow-xs'
                  : 'border-slate-800 bg-slate-950/70 hover:border-slate-700 hover:bg-slate-900'
              }`}
            >
              <div className="flex items-center justify-between w-full mb-2">
                <span className="font-mono text-xs font-bold text-white">{opt.title}</span>
                {timeFormat === opt.id && (
                  <Badge variant="warning" size="xs">
                    Activo
                  </Badge>
                )}
              </div>
              <p className="text-xs text-slate-400 leading-relaxed mb-2">
                {opt.desc} (ej: <span className="font-mono text-slate-200">{opt.example}</span>).
              </p>
            </button>
          ))}
        </div>

        <div className="flex items-center justify-between rounded-xl border border-slate-800/80 bg-slate-950/50 p-3 mt-2">
          <div className="space-y-0.5">
            <span className="text-xs font-bold text-white block">Mostrar Segundos (:SS)</span>
            <p className="text-xs text-slate-400">
              Incluye los segundos en las horas de órdenes, sincronizaciones y eventos temporales.
            </p>
          </div>
          <Switch
            size="sm"
            checked={timeShowSeconds}
            onChange={(checked) => setPref('timeShowSeconds', checked)}
          />
        </div>
      </div>

      {/* Bloque 4: Mensajes Emergentes y Toasts */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-5 shadow-sm space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-slate-700/80 bg-slate-800/80 text-amber-400">
              <Bell className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-white">Notificaciones Emergentes en Pantalla</h3>
              <p className="text-xs text-slate-400">
                Mensajes flotantes en la esquina inferior al completar sincronizaciones
              </p>
            </div>
          </div>
          <Button
            type="button"
            variant={toastsEnabled ? 'emerald' : 'secondary'}
            size="sm"
            icon={Bell}
            onClick={() => setPref('toastsEnabled', !toastsEnabled)}
          >
            {toastsEnabled ? 'Mensajes Activos' : 'Silenciados'}
          </Button>
        </div>

        <p className="text-xs text-slate-400 leading-relaxed">
          Muestra pequeñas etiquetas discretas como{' '}
          <span className="text-slate-300 font-mono">"+2 nuevas órdenes sincronizadas"</span> o{' '}
          <span className="text-slate-300 font-mono">"Al día con Binance P2P"</span> cuando finaliza cada ciclo de polling en segundo plano.
        </p>
      </div>
    </div>
  );
}

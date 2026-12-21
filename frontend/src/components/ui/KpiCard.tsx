import React from 'react';
import type { LucideIcon } from 'lucide-react';
import { cn } from '../../lib/format';

type Accent = 'slate' | 'indigo' | 'emerald' | 'amber' | 'rose' | 'teal';

const accentStyles: Record<Accent, { bg: string; icon: string }> = {
  slate: { bg: 'bg-slate-100', icon: 'text-slate-700' },
  indigo: { bg: 'bg-indigo-50', icon: 'text-indigo-600' },
  emerald: { bg: 'bg-emerald-50', icon: 'text-emerald-600' },
  amber: { bg: 'bg-amber-50', icon: 'text-amber-600' },
  rose: { bg: 'bg-rose-50', icon: 'text-rose-600' },
  teal: { bg: 'bg-teal-50', icon: 'text-teal-600' },
};

interface KpiCardProps {
  label: string;
  value: string | number;
  subtitle?: string;
  icon: LucideIcon;
  accent?: Accent;
}

export const KpiCard: React.FC<KpiCardProps> = ({
  label,
  value,
  subtitle,
  icon: Icon,
  accent = 'indigo',
}) => {
  const styles = accentStyles[accent];
  return (
    <div className="rounded-xl border border-slate-200/80 bg-white p-5 shadow-xs transition-shadow hover:shadow-sm">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="text-xs font-medium uppercase tracking-wider text-slate-500">{label}</p>
          <p className="tabular-nums mt-2 text-2xl font-semibold tracking-tight text-slate-900">
            {value}
          </p>
          {subtitle && <p className="mt-1 text-xs text-slate-500">{subtitle}</p>}
        </div>
        <div className={cn('flex h-10 w-10 shrink-0 items-center justify-center rounded-lg', styles.bg)}>
          <Icon className={cn('h-5 w-5', styles.icon)} />
        </div>
      </div>
    </div>
  );
};

import React from 'react';
import { cn } from '../../lib/format';

type BadgeTone = 'slate' | 'emerald' | 'amber' | 'rose' | 'indigo' | 'teal' | 'sky';

const toneClasses: Record<BadgeTone, string> = {
  slate: 'bg-slate-100 text-slate-700 ring-slate-200',
  emerald: 'bg-emerald-50 text-emerald-700 ring-emerald-200/80',
  amber: 'bg-amber-50 text-amber-700 ring-amber-200/80',
  rose: 'bg-rose-50 text-rose-700 ring-rose-200/80',
  indigo: 'bg-indigo-50 text-indigo-700 ring-indigo-200/80',
  teal: 'bg-teal-50 text-teal-700 ring-teal-200/80',
  sky: 'bg-sky-50 text-sky-700 ring-sky-200/80',
};

const statusToneMap: Record<string, BadgeTone> = {
  // Purchase Orders
  DRAFT: 'slate',
  PENDING: 'amber',
  APPROVED: 'indigo',
  ORDERED: 'sky',
  RECEIVED: 'emerald',
  CANCELLED: 'rose',
  // Replenishment
  DISMISSED: 'slate',
  // Stock movements
  IN: 'emerald',
  PO_RECEIPT: 'teal',
  OUT: 'rose',
  TRANSFER: 'sky',
  ADJUSTMENT: 'amber',
  // Roles
  ADMIN: 'indigo',
  STORE_MANAGER: 'teal',
  // Stock status
  LOW_STOCK: 'rose',
  HEALTHY: 'emerald',
};

interface StatusBadgeProps {
  status: string;
  label?: string;
  tone?: BadgeTone;
}

export const StatusBadge: React.FC<StatusBadgeProps> = ({ status, label, tone }) => {
  const resolvedTone = tone ?? statusToneMap[status.toUpperCase()] ?? 'slate';
  const displayText = label ?? status.replace(/_/g, ' ');
  return (
    <span
      className={cn(
        'inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset whitespace-nowrap',
        toneClasses[resolvedTone]
      )}
    >
      {displayText}
    </span>
  );
};

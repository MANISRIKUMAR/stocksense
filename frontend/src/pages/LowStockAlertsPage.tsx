import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import { RefreshCw, AlertTriangle } from 'lucide-react';
import { api, buildQueryString } from '../lib/api';
import { formatCurrency } from '../lib/format';
import { useToast } from '../context/ToastContext';
import type { GenerateReplenishmentResponse, InventoryItem, StoreWithStats } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { StatusBadge } from '../components/ui/StatusBadge';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

export const LowStockAlertsPage: React.FC = () => {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { success, error: toastError } = useToast();
  const [storeId, setStoreId] = useState('');

  const { data: stores } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['low-stock', storeId],
    queryFn: () =>
      api.get<InventoryItem[]>(
        `/api/inventory/low-stock${buildQueryString({ store_id: storeId })}`
      ),
  });

  const generateMutation = useMutation({
    mutationFn: () =>
      api.post<GenerateReplenishmentResponse>('/api/replenishment/generate', {
        store_id: storeId || undefined,
      }),
    onSuccess: (res) => {
      success(
        'Replenishment scan complete',
        `Created ${res.generated_count} new suggestion(s), refreshed ${res.skipped_duplicates} existing.`
      );
      void queryClient.invalidateQueries({ queryKey: ['replenishment'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
      navigate('/replenishment');
    },
    onError: (err) => toastError('Generation failed', err instanceof Error ? err.message : undefined),
  });

  return (
    <div>
      <PageHeader
        title="Low Stock Alerts"
        description="Products currently below their configured reorder threshold across your stores."
        actions={
          <button
            type="button"
            disabled={generateMutation.isPending}
            onClick={() => generateMutation.mutate()}
            className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
          >
            <RefreshCw className={`h-4 w-4 ${generateMutation.isPending ? 'animate-spin' : ''}`} />
            Generate replenishment suggestions
          </button>
        }
      />

      <div className="mb-4 flex items-center justify-between gap-3 rounded-xl border border-slate-200/80 bg-white p-4 shadow-xs">
        <div className="flex items-center gap-2 text-sm text-slate-600">
          <AlertTriangle className="h-4 w-4 text-rose-500" />
          <span className="tabular-nums font-semibold text-slate-900">{data?.length ?? 0}</span>{' '}
          SKU-store alert(s) active
        </div>
        <select
          value={storeId}
          onChange={(e) => setStoreId(e.target.value)}
          className="rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-700 outline-none focus:border-teal-500"
        >
          <option value="">All accessible stores</option>
          {(stores ?? []).map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Scanning low-stock items..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load low-stock alerts'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : !data || data.length === 0 ? (
          <EmptyState
            title="All stock levels are healthy"
            description="Every SKU in your accessible stores is at or above its reorder threshold."
          />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                <tr>
                  <th className="px-4 py-3">Product</th>
                  <th className="px-4 py-3">Store</th>
                  <th className="px-4 py-3 text-right">Current</th>
                  <th className="px-4 py-3 text-right">Threshold</th>
                  <th className="px-4 py-3 text-right">Target</th>
                  <th className="px-4 py-3 text-right">Suggested Order</th>
                  <th className="px-4 py-3 text-right">Est. Cost</th>
                  <th className="px-4 py-3">Severity</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {data.map((item) => {
                  const suggested = Math.max(0, item.target_stock - item.quantity);
                  const estCost = suggested * Number(item.unit_price);
                  const isCritical = item.quantity === 0 || item.quantity <= item.reorder_threshold * 0.5;
                  return (
                    <tr key={item.id} className="hover:bg-slate-50/60">
                      <td className="px-4 py-3">
                        <p className="font-medium text-slate-900">{item.product_name}</p>
                        <p className="font-mono text-xs text-slate-500">{item.sku}</p>
                      </td>
                      <td className="px-4 py-3 text-slate-700">{item.store_name}</td>
                      <td className="tabular-nums px-4 py-3 text-right font-semibold text-rose-600">
                        {item.quantity}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {item.reorder_threshold}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {item.target_stock}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right font-semibold text-teal-700">
                        +{suggested}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-700">
                        {formatCurrency(estCost)}
                      </td>
                      <td className="px-4 py-3">
                        <StatusBadge
                          status={isCritical ? 'CRITICAL' : 'LOW'}
                          label={isCritical ? 'Critical' : 'Low Stock'}
                          tone={isCritical ? 'rose' : 'amber'}
                        />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};

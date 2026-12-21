import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { RefreshCw, ShoppingCart, XCircle } from 'lucide-react';
import { api, buildQueryString } from '../lib/api';
import { formatCurrency, formatDateTime } from '../lib/format';
import { useToast } from '../context/ToastContext';
import type {
  GenerateReplenishmentResponse,
  PaginatedResponse,
  ReplenishmentSuggestion,
  StoreWithStats,
} from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { Pagination } from '../components/ui/Pagination';
import { StatusBadge } from '../components/ui/StatusBadge';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

export const ReplenishmentPage: React.FC = () => {
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [storeId, setStoreId] = useState('');
  const [status, setStatus] = useState('PENDING');
  const [page, setPage] = useState(1);

  const { data: stores } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['replenishment', { page, storeId, status }],
    queryFn: () =>
      api.get<PaginatedResponse<ReplenishmentSuggestion>>(
        `/api/replenishment/suggestions${buildQueryString({
          page,
          limit: 15,
          store_id: storeId,
          status,
        })}`
      ),
  });

  const generateMutation = useMutation({
    mutationFn: () =>
      api.post<GenerateReplenishmentResponse>('/api/replenishment/generate', {
        store_id: storeId || undefined,
      }),
    onSuccess: (res) => {
      success(
        'Replenishment engine finished',
        `Evaluated ${res.evaluated_pairs} pair(s): ${res.generated_count} created, ${res.skipped_duplicates} already pending.`
      );
      void queryClient.invalidateQueries({ queryKey: ['replenishment'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Generation failed', err instanceof Error ? err.message : undefined),
  });

  const convertMutation = useMutation({
    mutationFn: (id: string) => api.post(`/api/replenishment/suggestions/${id}/convert-to-po`),
    onSuccess: () => {
      success('Purchase order created', 'Suggestion converted into a PENDING purchase order.');
      void queryClient.invalidateQueries({ queryKey: ['replenishment'] });
      void queryClient.invalidateQueries({ queryKey: ['purchase-orders'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Conversion failed', err instanceof Error ? err.message : undefined),
  });

  const dismissMutation = useMutation({
    mutationFn: (id: string) => api.put(`/api/replenishment/suggestions/${id}/dismiss`),
    onSuccess: () => {
      success('Suggestion dismissed');
      void queryClient.invalidateQueries({ queryKey: ['replenishment'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Dismiss failed', err instanceof Error ? err.message : undefined),
  });

  return (
    <div>
      <PageHeader
        title="Replenishment Suggestions"
        description="Automated reorder engine computing (target stock − current stock) without duplicates."
        actions={
          <button
            type="button"
            disabled={generateMutation.isPending}
            onClick={() => generateMutation.mutate()}
            className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
          >
            <RefreshCw className={`h-4 w-4 ${generateMutation.isPending ? 'animate-spin' : ''}`} />
            {generateMutation.isPending ? 'Running engine...' : 'Run replenishment engine'}
          </button>
        }
      />

      <div className="mb-4 flex flex-col gap-3 rounded-xl border border-slate-200/80 bg-white p-4 shadow-xs sm:flex-row">
        <select
          value={storeId}
          onChange={(e) => {
            setStoreId(e.target.value);
            setPage(1);
          }}
          className="rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-700 outline-none focus:border-teal-500"
        >
          <option value="">All accessible stores</option>
          {(stores ?? []).map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>

        <select
          value={status}
          onChange={(e) => {
            setStatus(e.target.value);
            setPage(1);
          }}
          className="rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-700 outline-none focus:border-teal-500"
        >
          <option value="">All statuses</option>
          <option value="PENDING">Pending</option>
          <option value="ORDERED">Ordered</option>
          <option value="DISMISSED">Dismissed</option>
        </select>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Loading replenishment suggestions..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load suggestions'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : !data || data.items.length === 0 ? (
          <EmptyState
            title="No suggestions match this filter"
            description="Run the replenishment engine to evaluate current stock levels against reorder thresholds."
          />
        ) : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                  <tr>
                    <th className="px-4 py-3">Product</th>
                    <th className="px-4 py-3">Store</th>
                    <th className="px-4 py-3 text-right">Stock / Threshold</th>
                    <th className="px-4 py-3 text-right">Target</th>
                    <th className="px-4 py-3 text-right">Suggested Qty</th>
                    <th className="px-4 py-3 text-right">Est. Cost</th>
                    <th className="px-4 py-3">Status</th>
                    <th className="px-4 py-3">Updated</th>
                    <th className="px-4 py-3 text-right">Actions</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {data.items.map((item) => (
                    <tr key={item.id} className="hover:bg-slate-50/60">
                      <td className="px-4 py-3">
                        <p className="font-medium text-slate-900">{item.product_name}</p>
                        <p className="font-mono text-xs text-slate-500">{item.sku}</p>
                      </td>
                      <td className="px-4 py-3 text-slate-700">{item.store_name}</td>
                      <td className="tabular-nums px-4 py-3 text-right">
                        <span className="font-semibold text-rose-600">{item.current_stock}</span>
                        <span className="text-slate-400"> / {item.reorder_threshold}</span>
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {item.target_stock}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right font-semibold text-teal-700">
                        {item.suggested_quantity}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-700">
                        {formatCurrency(item.estimated_cost)}
                      </td>
                      <td className="px-4 py-3">
                        <StatusBadge status={item.status} />
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-xs text-slate-500">
                        {formatDateTime(item.updated_at)}
                      </td>
                      <td className="px-4 py-3 text-right">
                        {item.status === 'PENDING' ? (
                          <div className="inline-flex items-center gap-1.5">
                            <button
                              type="button"
                              disabled={convertMutation.isPending}
                              onClick={() => convertMutation.mutate(item.id)}
                              className="inline-flex items-center gap-1 rounded-lg bg-teal-600 px-2.5 py-1.5 text-xs font-medium text-white hover:bg-teal-700 disabled:opacity-60"
                            >
                              <ShoppingCart className="h-3.5 w-3.5" />
                              Create PO
                            </button>
                            <button
                              type="button"
                              disabled={dismissMutation.isPending}
                              onClick={() => dismissMutation.mutate(item.id)}
                              className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 hover:text-rose-600"
                              aria-label="Dismiss suggestion"
                            >
                              <XCircle className="h-4 w-4" />
                            </button>
                          </div>
                        ) : (
                          <span className="text-xs text-slate-400">—</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <Pagination
              page={data.page}
              totalPages={data.total_pages}
              total={data.total}
              limit={data.limit}
              onPageChange={setPage}
            />
          </>
        )}
      </div>
    </div>
  );
};

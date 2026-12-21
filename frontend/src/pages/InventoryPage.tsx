import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useSearchParams } from 'react-router-dom';
import { Search, SlidersHorizontal } from 'lucide-react';
import { api, buildQueryString } from '../lib/api';
import { formatCurrency, formatDateTime, formatNumber } from '../lib/format';
import { useToast } from '../context/ToastContext';
import type { InventoryItem, PaginatedResponse, StoreWithStats } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { Pagination } from '../components/ui/Pagination';
import { StatusBadge } from '../components/ui/StatusBadge';
import { Modal } from '../components/ui/Modal';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

export const InventoryPage: React.FC = () => {
  const [searchParams, setSearchParams] = useSearchParams();
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [storeId, setStoreId] = useState(searchParams.get('store_id') ?? '');
  const [search, setSearch] = useState('');
  const [lowStockOnly, setLowStockOnly] = useState(false);
  const [page, setPage] = useState(1);

  const [selected, setSelected] = useState<InventoryItem | null>(null);
  const [newQty, setNewQty] = useState('');
  const [reference, setReference] = useState('');

  const { data: stores } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['inventory', { page, storeId, search, lowStockOnly }],
    queryFn: () =>
      api.get<PaginatedResponse<InventoryItem>>(
        `/api/inventory${buildQueryString({
          page,
          limit: 15,
          store_id: storeId,
          search: search.trim(),
          low_stock_only: lowStockOnly ? 'true' : undefined,
        })}`
      ),
  });

  const updateMutation = useMutation({
    mutationFn: () =>
      api.put<InventoryItem>(`/api/inventory/${selected!.id}`, {
        quantity: Number(newQty),
        reference: reference.trim() || 'CYCLE-COUNT',
      }),
    onSuccess: () => {
      success('Inventory updated', 'Stock level and movement ledger updated atomically.');
      setSelected(null);
      setReference('');
      void queryClient.invalidateQueries({ queryKey: ['inventory'] });
      void queryClient.invalidateQueries({ queryKey: ['movements'] });
      void queryClient.invalidateQueries({ queryKey: ['low-stock'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Update failed', err instanceof Error ? err.message : undefined),
  });

  const openAdjust = (item: InventoryItem) => {
    setSelected(item);
    setNewQty(String(item.quantity));
    setReference('CYCLE-COUNT');
  };

  return (
    <div>
      <PageHeader
        title="Inventory Levels"
        description="Live SKU quantities per store with transactional stock updates."
      />

      <div className="mb-4 flex flex-col gap-3 rounded-xl border border-slate-200/80 bg-white p-4 shadow-xs md:flex-row md:items-center">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-slate-400" />
          <input
            type="search"
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              setPage(1);
            }}
            placeholder="Search SKU, product, or store..."
            className="w-full rounded-lg border border-slate-200 py-2 pl-9 pr-3 text-sm outline-none focus:border-teal-500"
          />
        </div>

        <select
          value={storeId}
          onChange={(e) => {
            const val = e.target.value;
            setStoreId(val);
            setPage(1);
            if (val) setSearchParams({ store_id: val });
            else setSearchParams({});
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

        <label className="inline-flex cursor-pointer items-center gap-2 rounded-lg border border-slate-200 px-3 py-2 text-sm text-slate-700">
          <input
            type="checkbox"
            checked={lowStockOnly}
            onChange={(e) => {
              setLowStockOnly(e.target.checked);
              setPage(1);
            }}
            className="h-4 w-4 rounded border-slate-300 text-teal-600 focus:ring-teal-500"
          />
          Low stock only
        </label>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Loading inventory..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load inventory'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : !data || data.items.length === 0 ? (
          <EmptyState
            title="No inventory records found"
            description="Try adjusting your store or search filter."
          />
        ) : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                  <tr>
                    <th className="px-4 py-3">Product</th>
                    <th className="px-4 py-3">Store</th>
                    <th className="px-4 py-3 text-right">Quantity</th>
                    <th className="px-4 py-3 text-right">Threshold</th>
                    <th className="px-4 py-3 text-right">Unit Value</th>
                    <th className="px-4 py-3">Status</th>
                    <th className="px-4 py-3">Updated</th>
                    <th className="px-4 py-3 text-right">Action</th>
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
                      <td className="tabular-nums px-4 py-3 text-right font-semibold text-slate-900">
                        {formatNumber(item.quantity)}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-500">
                        {item.reorder_threshold} / {item.target_stock}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {formatCurrency(item.unit_price)}
                      </td>
                      <td className="px-4 py-3">
                        <StatusBadge
                          status={item.is_low_stock ? 'LOW_STOCK' : 'HEALTHY'}
                          label={item.is_low_stock ? 'Low Stock' : 'Healthy'}
                        />
                      </td>
                      <td className="px-4 py-3 text-xs text-slate-500">
                        {formatDateTime(item.updated_at)}
                      </td>
                      <td className="px-4 py-3 text-right">
                        <button
                          type="button"
                          onClick={() => openAdjust(item)}
                          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
                        >
                          <SlidersHorizontal className="h-3.5 w-3.5" />
                          Update
                        </button>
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

      <Modal
        open={Boolean(selected)}
        onClose={() => setSelected(null)}
        title="Update Stock Quantity"
        description={
          selected
            ? `${selected.product_name} (${selected.sku}) at ${selected.store_name}`
            : undefined
        }
        size="sm"
      >
        {selected && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              updateMutation.mutate();
            }}
            className="space-y-4"
          >
            <div className="rounded-lg bg-slate-50 p-3 text-xs text-slate-600">
              Current quantity:{' '}
              <span className="tabular-nums font-semibold text-slate-900">{selected.quantity}</span>{' '}
              · Reorder threshold:{' '}
              <span className="tabular-nums font-semibold text-slate-900">
                {selected.reorder_threshold}
              </span>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">New Quantity *</label>
              <input
                required
                type="number"
                min="0"
                value={newQty}
                onChange={(e) => setNewQty(e.target.value)}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Reference Note</label>
              <input
                value={reference}
                onChange={(e) => setReference(e.target.value)}
                placeholder="CYCLE-COUNT / RESTOCK-01"
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>

            <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
              <button
                type="button"
                onClick={() => setSelected(null)}
                className="rounded-lg border border-slate-200 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={updateMutation.isPending}
                className="rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
              >
                {updateMutation.isPending ? 'Saving...' : 'Save stock level'}
              </button>
            </div>
          </form>
        )}
      </Modal>
    </div>
  );
};

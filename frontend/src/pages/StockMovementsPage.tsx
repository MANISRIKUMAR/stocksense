import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus } from 'lucide-react';
import { api, buildQueryString } from '../lib/api';
import { formatDateTime } from '../lib/format';
import { useToast } from '../context/ToastContext';
import type {
  MovementType,
  PaginatedResponse,
  Product,
  StockMovement,
  StoreWithStats,
} from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { Pagination } from '../components/ui/Pagination';
import { StatusBadge } from '../components/ui/StatusBadge';
import { Modal } from '../components/ui/Modal';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

const movementTypes: MovementType[] = ['IN', 'OUT', 'ADJUSTMENT', 'TRANSFER', 'PO_RECEIPT'];

export const StockMovementsPage: React.FC = () => {
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [storeId, setStoreId] = useState('');
  const [movementType, setMovementType] = useState('');
  const [page, setPage] = useState(1);

  const [modalOpen, setModalOpen] = useState(false);
  const [formStore, setFormStore] = useState('');
  const [formProduct, setFormProduct] = useState('');
  const [formType, setFormType] = useState<MovementType>('IN');
  const [formQty, setFormQty] = useState('1');
  const [formRef, setFormRef] = useState('');

  const { data: stores } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const { data: productsPage } = useQuery({
    queryKey: ['products-all'],
    queryFn: () => api.get<PaginatedResponse<Product>>('/api/products?limit=100'),
  });

  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['movements', { page, storeId, movementType }],
    queryFn: () =>
      api.get<PaginatedResponse<StockMovement>>(
        `/api/inventory/movements${buildQueryString({
          page,
          limit: 15,
          store_id: storeId,
          movement_type: movementType,
        })}`
      ),
  });

  const recordMutation = useMutation({
    mutationFn: () =>
      api.post('/api/inventory/adjust', {
        store_id: formStore,
        product_id: formProduct,
        movement_type: formType,
        quantity: Number(formQty),
        reference: formRef.trim() || 'MANUAL-MOVEMENT',
      }),
    onSuccess: () => {
      success('Movement recorded', 'Stock level updated in PostgreSQL transaction.');
      setModalOpen(false);
      setFormQty('1');
      setFormRef('');
      void queryClient.invalidateQueries({ queryKey: ['movements'] });
      void queryClient.invalidateQueries({ queryKey: ['inventory'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Could not record movement', err instanceof Error ? err.message : undefined),
  });

  return (
    <div>
      <PageHeader
        title="Stock Movement History"
        description="Complete audit log of inbound receipts, sales deductions, transfers, and adjustments."
        actions={
          <button
            type="button"
            onClick={() => {
              if (!formStore && stores?.length) setFormStore(stores[0].id);
              if (!formProduct && productsPage?.items.length) setFormProduct(productsPage.items[0].id);
              setModalOpen(true);
            }}
            className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
          >
            <Plus className="h-4 w-4" />
            Record movement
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
          value={movementType}
          onChange={(e) => {
            setMovementType(e.target.value);
            setPage(1);
          }}
          className="rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-700 outline-none focus:border-teal-500"
        >
          <option value="">All movement types</option>
          {movementTypes.map((mt) => (
            <option key={mt} value={mt}>
              {mt.replace('_', ' ')}
            </option>
          ))}
        </select>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Loading stock movements..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load movements'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : !data || data.items.length === 0 ? (
          <EmptyState
            title="No stock movements recorded"
            description="Record an inventory adjustment or receive a purchase order to populate this log."
          />
        ) : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                  <tr>
                    <th className="px-4 py-3">Timestamp</th>
                    <th className="px-4 py-3">Product</th>
                    <th className="px-4 py-3">Store</th>
                    <th className="px-4 py-3">Type</th>
                    <th className="px-4 py-3 text-right">Quantity</th>
                    <th className="px-4 py-3">Reference</th>
                    <th className="px-4 py-3">Recorded By</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {data.items.map((mv) => (
                    <tr key={mv.id} className="hover:bg-slate-50/60">
                      <td className="whitespace-nowrap px-4 py-3 text-xs text-slate-500">
                        {formatDateTime(mv.created_at)}
                      </td>
                      <td className="px-4 py-3">
                        <p className="font-medium text-slate-900">{mv.product_name}</p>
                        <p className="font-mono text-xs text-slate-500">{mv.sku}</p>
                      </td>
                      <td className="px-4 py-3 text-slate-700">{mv.store_name}</td>
                      <td className="px-4 py-3">
                        <StatusBadge status={mv.movement_type} />
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right font-semibold text-slate-900">
                        {mv.movement_type === 'OUT' || mv.movement_type === 'TRANSFER'
                          ? `-${Math.abs(mv.quantity)}`
                          : mv.quantity > 0
                          ? `+${mv.quantity}`
                          : mv.quantity}
                      </td>
                      <td className="px-4 py-3 font-mono text-xs text-slate-600">
                        {mv.reference || '-'}
                      </td>
                      <td className="px-4 py-3 text-xs text-slate-600">
                        {mv.created_by_name ?? 'System'}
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
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        title="Record Stock Movement"
        description="Atomically updates store stock levels and writes an audit trail record."
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            recordMutation.mutate();
          }}
          className="space-y-4"
        >
          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Store *</label>
              <select
                required
                value={formStore}
                onChange={(e) => setFormStore(e.target.value)}
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-teal-500"
              >
                <option value="">Select store</option>
                {(stores ?? []).map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Movement Type *</label>
              <select
                value={formType}
                onChange={(e) => setFormType(e.target.value as MovementType)}
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-teal-500"
              >
                <option value="IN">IN (Add stock)</option>
                <option value="OUT">OUT (Remove stock)</option>
                <option value="ADJUSTMENT">ADJUSTMENT (+/- delta)</option>
                <option value="TRANSFER">TRANSFER (Outbound)</option>
                <option value="PO_RECEIPT">PO RECEIPT</option>
              </select>
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Product *</label>
            <select
              required
              value={formProduct}
              onChange={(e) => setFormProduct(e.target.value)}
              className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-teal-500"
            >
              <option value="">Select product</option>
              {(productsPage?.items ?? []).map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.sku})
                </option>
              ))}
            </select>
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Quantity *</label>
              <input
                required
                type="number"
                value={formQty}
                onChange={(e) => setFormQty(e.target.value)}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Reference</label>
              <input
                value={formRef}
                onChange={(e) => setFormRef(e.target.value)}
                placeholder="DELIVERY-1042"
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>
          </div>

          <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
            <button
              type="button"
              onClick={() => setModalOpen(false)}
              className="rounded-lg border border-slate-200 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={recordMutation.isPending}
              className="rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
            >
              {recordMutation.isPending ? 'Recording...' : 'Record movement'}
            </button>
          </div>
        </form>
      </Modal>
    </div>
  );
};

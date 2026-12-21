import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, Eye, Trash2 } from 'lucide-react';
import { api, buildQueryString } from '../lib/api';
import { formatCurrency, formatDateTime, shortId } from '../lib/format';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import type {
  PaginatedResponse,
  Product,
  PurchaseOrderDetail,
  PurchaseOrderStatus,
  PurchaseOrderSummary,
  StoreWithStats,
} from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { Pagination } from '../components/ui/Pagination';
import { StatusBadge } from '../components/ui/StatusBadge';
import { Modal } from '../components/ui/Modal';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

interface DraftLine {
  product_id: string;
  quantity: string;
}

export const PurchaseOrdersPage: React.FC = () => {
  const { isAdmin } = useAuth();
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [storeId, setStoreId] = useState('');
  const [status, setStatus] = useState('');
  const [page, setPage] = useState(1);

  const [createOpen, setCreateOpen] = useState(false);
  const [newStoreId, setNewStoreId] = useState('');
  const [newNotes, setNewNotes] = useState('');
  const [lines, setLines] = useState<DraftLine[]>([{ product_id: '', quantity: '10' }]);

  const [detailId, setDetailId] = useState<string | null>(null);

  const { data: stores } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const { data: productsPage } = useQuery({
    queryKey: ['products-all'],
    queryFn: () => api.get<PaginatedResponse<Product>>('/api/products?limit=100'),
  });

  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['purchase-orders', { page, storeId, status }],
    queryFn: () =>
      api.get<PaginatedResponse<PurchaseOrderSummary>>(
        `/api/purchase-orders${buildQueryString({
          page,
          limit: 12,
          store_id: storeId,
          status,
        })}`
      ),
  });

  const { data: detail, isLoading: detailLoading } = useQuery({
    queryKey: ['purchase-order-detail', detailId],
    queryFn: () => api.get<PurchaseOrderDetail>(`/api/purchase-orders/${detailId}`),
    enabled: Boolean(detailId),
  });

  const createMutation = useMutation({
    mutationFn: () =>
      api.post<PurchaseOrderDetail>('/api/purchase-orders', {
        store_id: newStoreId,
        notes: newNotes.trim(),
        items: lines
          .filter((l) => l.product_id && Number(l.quantity) > 0)
          .map((l) => ({ product_id: l.product_id, quantity: Number(l.quantity) })),
      }),
    onSuccess: () => {
      success('Purchase order created', 'Server calculated total amount from authoritative pricing.');
      setCreateOpen(false);
      setNewNotes('');
      setLines([{ product_id: '', quantity: '10' }]);
      void queryClient.invalidateQueries({ queryKey: ['purchase-orders'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Create PO failed', err instanceof Error ? err.message : undefined),
  });

  const statusMutation = useMutation({
    mutationFn: ({ id, nextStatus }: { id: string; nextStatus: PurchaseOrderStatus }) =>
      api.put<PurchaseOrderDetail>(`/api/purchase-orders/${id}/status`, { status: nextStatus }),
    onSuccess: (updated) => {
      success(
        `PO ${shortId(updated.id)} updated`,
        updated.status === 'RECEIVED'
          ? 'Inventory stock levels and movement ledger have been updated.'
          : `Status changed to ${updated.status}.`
      );
      void queryClient.invalidateQueries({ queryKey: ['purchase-orders'] });
      void queryClient.invalidateQueries({ queryKey: ['purchase-order-detail', updated.id] });
      void queryClient.invalidateQueries({ queryKey: ['inventory'] });
      void queryClient.invalidateQueries({ queryKey: ['movements'] });
      void queryClient.invalidateQueries({ queryKey: ['replenishment'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Status update failed', err instanceof Error ? err.message : undefined),
  });

  const getAvailableTransitions = (current: PurchaseOrderStatus): PurchaseOrderStatus[] => {
    switch (current) {
      case 'DRAFT':
        return ['PENDING', 'CANCELLED'];
      case 'PENDING':
        return isAdmin ? ['APPROVED', 'CANCELLED'] : ['CANCELLED'];
      case 'APPROVED':
        return isAdmin ? ['ORDERED', 'RECEIVED', 'CANCELLED'] : ['RECEIVED', 'CANCELLED'];
      case 'ORDERED':
        return ['RECEIVED', 'CANCELLED'];
      default:
        return [];
    }
  };

  return (
    <div>
      <PageHeader
        title="Purchase Orders"
        description="Create, approve, and receive store replenishment orders with atomic stock updates."
        actions={
          <button
            type="button"
            onClick={() => {
              if (!newStoreId && stores?.length) setNewStoreId(stores[0].id);
              setCreateOpen(true);
            }}
            className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
          >
            <Plus className="h-4 w-4" />
            New purchase order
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
          {['DRAFT', 'PENDING', 'APPROVED', 'ORDERED', 'RECEIVED', 'CANCELLED'].map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Loading purchase orders..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load purchase orders'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : !data || data.items.length === 0 ? (
          <EmptyState
            title="No purchase orders found"
            description="Create a purchase order manually or convert a replenishment suggestion."
          />
        ) : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                  <tr>
                    <th className="px-4 py-3">Order ID</th>
                    <th className="px-4 py-3">Store</th>
                    <th className="px-4 py-3">Status</th>
                    <th className="px-4 py-3 text-right">Items</th>
                    <th className="px-4 py-3 text-right">Total Amount</th>
                    <th className="px-4 py-3">Created By</th>
                    <th className="px-4 py-3">Created</th>
                    <th className="px-4 py-3 text-right">Details</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {data.items.map((po) => (
                    <tr key={po.id} className="hover:bg-slate-50/60">
                      <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-800">
                        PO-{shortId(po.id)}
                      </td>
                      <td className="px-4 py-3 text-slate-700">{po.store_name}</td>
                      <td className="px-4 py-3">
                        <StatusBadge status={po.status} />
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {po.item_count}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right font-semibold text-slate-900">
                        {formatCurrency(po.total_amount)}
                      </td>
                      <td className="px-4 py-3 text-xs text-slate-600">
                        {po.created_by_name ?? 'System'}
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-xs text-slate-500">
                        {formatDateTime(po.created_at)}
                      </td>
                      <td className="px-4 py-3 text-right">
                        <button
                          type="button"
                          onClick={() => setDetailId(po.id)}
                          className="inline-flex items-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
                        >
                          <Eye className="h-3.5 w-3.5" />
                          View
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

      {/* Create PO Modal */}
      <Modal
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        title="Create Purchase Order"
        description="Line item unit prices and order totals are verified server-side."
        size="lg"
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            createMutation.mutate();
          }}
          className="space-y-4"
        >
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Destination Store *</label>
            <select
              required
              value={newStoreId}
              onChange={(e) => setNewStoreId(e.target.value)}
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

          <div className="space-y-2.5">
            <div className="flex items-center justify-between">
              <label className="text-xs font-medium text-slate-700">Line Items *</label>
              <button
                type="button"
                onClick={() => setLines([...lines, { product_id: '', quantity: '10' }])}
                className="text-xs font-semibold text-teal-700 hover:text-teal-800"
              >
                + Add item
              </button>
            </div>
            {lines.map((line, idx) => (
              <div key={idx} className="flex items-center gap-2">
                <select
                  required
                  value={line.product_id}
                  onChange={(e) =>
                    setLines(lines.map((l, i) => (i === idx ? { ...l, product_id: e.target.value } : l)))
                  }
                  className="flex-1 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-teal-500"
                >
                  <option value="">Select product</option>
                  {(productsPage?.items ?? []).map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name} ({p.sku}) — {formatCurrency(p.unit_price)}
                    </option>
                  ))}
                </select>
                <input
                  required
                  type="number"
                  min="1"
                  value={line.quantity}
                  onChange={(e) =>
                    setLines(lines.map((l, i) => (i === idx ? { ...l, quantity: e.target.value } : l)))
                  }
                  className="w-24 rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
                  placeholder="Qty"
                />
                {lines.length > 1 && (
                  <button
                    type="button"
                    onClick={() => setLines(lines.filter((_, i) => i !== idx))}
                    className="rounded-lg p-2 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                    aria-label="Remove line item"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                )}
              </div>
            ))}
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Notes</label>
            <textarea
              rows={2}
              value={newNotes}
              onChange={(e) => setNewNotes(e.target.value)}
              placeholder="Optional delivery instructions or supplier reference"
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
          </div>

          <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
            <button
              type="button"
              onClick={() => setCreateOpen(false)}
              className="rounded-lg border border-slate-200 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={createMutation.isPending}
              className="rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
            >
              {createMutation.isPending ? 'Creating...' : 'Create order'}
            </button>
          </div>
        </form>
      </Modal>

      {/* PO Detail Modal */}
      <Modal
        open={Boolean(detailId)}
        onClose={() => setDetailId(null)}
        title={detail ? `Purchase Order PO-${shortId(detail.id)}` : 'Purchase Order Details'}
        size="lg"
      >
        {detailLoading || !detail ? (
          <LoadingSpinner label="Loading order details..." />
        ) : (
          <div className="space-y-5">
            <div className="grid gap-3 rounded-xl bg-slate-50 p-4 text-sm sm:grid-cols-3">
              <div>
                <p className="text-xs text-slate-500">Store</p>
                <p className="font-semibold text-slate-900">{detail.store_name}</p>
              </div>
              <div>
                <p className="text-xs text-slate-500">Status</p>
                <div className="mt-1">
                  <StatusBadge status={detail.status} />
                </div>
              </div>
              <div>
                <p className="text-xs text-slate-500">Total Amount</p>
                <p className="tabular-nums font-semibold text-slate-900">
                  {formatCurrency(detail.total_amount)}
                </p>
              </div>
            </div>

            {detail.notes && (
              <p className="rounded-lg border border-slate-100 bg-white p-3 text-xs text-slate-600">
                <span className="font-semibold text-slate-800">Notes:</span> {detail.notes}
              </p>
            )}

            <div className="overflow-hidden rounded-xl border border-slate-200">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-slate-100 bg-slate-50 text-xs font-semibold uppercase text-slate-500">
                  <tr>
                    <th className="px-4 py-2.5">SKU</th>
                    <th className="px-4 py-2.5">Product</th>
                    <th className="px-4 py-2.5 text-right">Qty</th>
                    <th className="px-4 py-2.5 text-right">Unit Price</th>
                    <th className="px-4 py-2.5 text-right">Line Total</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {detail.items.map((item) => (
                    <tr key={item.id}>
                      <td className="px-4 py-2.5 font-mono text-xs text-slate-600">{item.sku}</td>
                      <td className="px-4 py-2.5 font-medium text-slate-900">{item.product_name}</td>
                      <td className="tabular-nums px-4 py-2.5 text-right">{item.quantity}</td>
                      <td className="tabular-nums px-4 py-2.5 text-right">
                        {formatCurrency(item.unit_price)}
                      </td>
                      <td className="tabular-nums px-4 py-2.5 text-right font-semibold">
                        {formatCurrency(item.line_total)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {getAvailableTransitions(detail.status).length > 0 && (
              <div className="flex flex-wrap items-center justify-end gap-2 border-t border-slate-100 pt-4">
                <span className="mr-auto text-xs text-slate-500">Update order workflow status:</span>
                {getAvailableTransitions(detail.status).map((next) => (
                  <button
                    key={next}
                    type="button"
                    disabled={statusMutation.isPending}
                    onClick={() => statusMutation.mutate({ id: detail.id, nextStatus: next })}
                    className={`rounded-lg px-3.5 py-2 text-xs font-semibold transition disabled:opacity-60 ${
                      next === 'CANCELLED'
                        ? 'border border-rose-200 bg-rose-50 text-rose-700 hover:bg-rose-100'
                        : next === 'RECEIVED'
                        ? 'bg-emerald-600 text-white hover:bg-emerald-700'
                        : 'bg-[#0B1220] text-white hover:bg-slate-800'
                    }`}
                  >
                    Mark {next}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}
      </Modal>
    </div>
  );
};

import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, Search, Pencil, Trash2, ArrowUpDown } from 'lucide-react';
import { api, buildQueryString } from '../lib/api';
import { formatCurrency, toNumber } from '../lib/format';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import type { PaginatedResponse, Product } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { Pagination } from '../components/ui/Pagination';
import { Modal } from '../components/ui/Modal';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

interface ProductFormState {
  sku: string;
  name: string;
  description: string;
  category: string;
  unit_price: string;
  reorder_threshold: string;
  target_stock: string;
}

const emptyForm: ProductFormState = {
  sku: '',
  name: '',
  description: '',
  category: '',
  unit_price: '0.00',
  reorder_threshold: '10',
  target_stock: '40',
};

export const ProductsPage: React.FC = () => {
  const { isAdmin } = useAuth();
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [search, setSearch] = useState('');
  const [category, setCategory] = useState('');
  const [sortBy, setSortBy] = useState('name');
  const [sortDir, setSortDir] = useState<'asc' | 'desc'>('asc');
  const [page, setPage] = useState(1);

  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<Product | null>(null);
  const [form, setForm] = useState<ProductFormState>(emptyForm);

  const queryKey = ['products', { page, search, category, sortBy, sortDir }];
  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey,
    queryFn: () =>
      api.get<PaginatedResponse<Product>>(
        `/api/products${buildQueryString({
          page,
          limit: 12,
          search: search.trim(),
          category,
          sort_by: sortBy,
          sort_dir: sortDir,
        })}`
      ),
  });

  const saveMutation = useMutation({
    mutationFn: async () => {
      const payload = {
        sku: form.sku.trim(),
        name: form.name.trim(),
        description: form.description.trim(),
        category: form.category.trim(),
        unit_price: Number(form.unit_price),
        reorder_threshold: Number(form.reorder_threshold),
        target_stock: Number(form.target_stock),
      };
      if (editing) {
        return api.put<Product>(`/api/products/${editing.id}`, payload);
      }
      return api.post<Product>('/api/products', payload);
    },
    onSuccess: () => {
      success(editing ? 'Product updated' : 'Product created');
      setModalOpen(false);
      setEditing(null);
      setForm(emptyForm);
      void queryClient.invalidateQueries({ queryKey: ['products'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
      void queryClient.invalidateQueries({ queryKey: ['inventory'] });
    },
    onError: (err) => toastError('Unable to save product', err instanceof Error ? err.message : undefined),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => api.delete(`/api/products/${id}`),
    onSuccess: () => {
      success('Product deleted');
      void queryClient.invalidateQueries({ queryKey: ['products'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Unable to delete product', err instanceof Error ? err.message : undefined),
  });

  const toggleSort = (column: string) => {
    if (sortBy === column) {
      setSortDir((prev) => (prev === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortBy(column);
      setSortDir('asc');
    }
    setPage(1);
  };

  const openCreate = () => {
    setEditing(null);
    setForm(emptyForm);
    setModalOpen(true);
  };

  const openEdit = (p: Product) => {
    setEditing(p);
    setForm({
      sku: p.sku,
      name: p.name,
      description: p.description,
      category: p.category,
      unit_price: String(toNumber(p.unit_price)),
      reorder_threshold: String(p.reorder_threshold),
      target_stock: String(p.target_stock),
    });
    setModalOpen(true);
  };

  const categories = Array.from(new Set((data?.items ?? []).map((p) => p.category))).sort();

  return (
    <div>
      <PageHeader
        title="Products Catalog"
        description="Manage SKUs, pricing, reorder thresholds, and target stock levels."
        actions={
          isAdmin && (
            <button
              type="button"
              onClick={openCreate}
              className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white transition hover:bg-slate-800"
            >
              <Plus className="h-4 w-4" />
              Add product
            </button>
          )
        }
      />

      <div className="mb-4 flex flex-col gap-3 rounded-xl border border-slate-200/80 bg-white p-4 shadow-xs sm:flex-row">
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-slate-400" />
          <input
            type="search"
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              setPage(1);
            }}
            placeholder="Search by SKU, name, or description..."
            className="w-full rounded-lg border border-slate-200 py-2 pl-9 pr-3 text-sm outline-none focus:border-teal-500 focus:ring-2 focus:ring-teal-500/20"
          />
        </div>
        <select
          value={category}
          onChange={(e) => {
            setCategory(e.target.value);
            setPage(1);
          }}
          className="rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-700 outline-none focus:border-teal-500"
        >
          <option value="">All categories</option>
          {categories.map((cat) => (
            <option key={cat} value={cat}>
              {cat}
            </option>
          ))}
        </select>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Loading products..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load products'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : !data || data.items.length === 0 ? (
          <EmptyState
            title="No products found"
            description="Adjust your search filter or add a new SKU to the catalog."
          />
        ) : (
          <>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                  <tr>
                    <th className="px-4 py-3">
                      <button type="button" onClick={() => toggleSort('sku')} className="inline-flex items-center gap-1 hover:text-slate-800">
                        SKU <ArrowUpDown className="h-3 w-3" />
                      </button>
                    </th>
                    <th className="px-4 py-3">
                      <button type="button" onClick={() => toggleSort('name')} className="inline-flex items-center gap-1 hover:text-slate-800">
                        Product <ArrowUpDown className="h-3 w-3" />
                      </button>
                    </th>
                    <th className="px-4 py-3">
                      <button type="button" onClick={() => toggleSort('category')} className="inline-flex items-center gap-1 hover:text-slate-800">
                        Category <ArrowUpDown className="h-3 w-3" />
                      </button>
                    </th>
                    <th className="px-4 py-3 text-right">
                      <button type="button" onClick={() => toggleSort('unit_price')} className="inline-flex items-center gap-1 hover:text-slate-800">
                        Unit Price <ArrowUpDown className="h-3 w-3" />
                      </button>
                    </th>
                    <th className="px-4 py-3 text-right">Reorder At</th>
                    <th className="px-4 py-3 text-right">Target Stock</th>
                    {isAdmin && <th className="px-4 py-3 text-right">Actions</th>}
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {data.items.map((product) => (
                    <tr key={product.id} className="hover:bg-slate-50/60">
                      <td className="px-4 py-3 font-mono text-xs font-medium text-slate-700">
                        {product.sku}
                      </td>
                      <td className="px-4 py-3">
                        <p className="font-medium text-slate-900">{product.name}</p>
                        {product.description && (
                          <p className="line-clamp-1 text-xs text-slate-500">{product.description}</p>
                        )}
                      </td>
                      <td className="px-4 py-3">
                        <span className="rounded-md bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">
                          {product.category}
                        </span>
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right font-medium text-slate-900">
                        {formatCurrency(product.unit_price)}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {product.reorder_threshold}
                      </td>
                      <td className="tabular-nums px-4 py-3 text-right text-slate-600">
                        {product.target_stock}
                      </td>
                      {isAdmin && (
                        <td className="px-4 py-3 text-right">
                          <div className="inline-flex items-center gap-1">
                            <button
                              type="button"
                              onClick={() => openEdit(product)}
                              className="rounded-md p-1.5 text-slate-500 hover:bg-slate-100 hover:text-indigo-600"
                              aria-label={`Edit ${product.name}`}
                            >
                              <Pencil className="h-4 w-4" />
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                if (window.confirm(`Delete product "${product.name}"?`)) {
                                  deleteMutation.mutate(product.id);
                                }
                              }}
                              className="rounded-md p-1.5 text-slate-500 hover:bg-rose-50 hover:text-rose-600"
                              aria-label={`Delete ${product.name}`}
                            >
                              <Trash2 className="h-4 w-4" />
                            </button>
                          </div>
                        </td>
                      )}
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
        title={editing ? 'Edit Product' : 'Add New Product'}
        description="Configure pricing and automated replenishment thresholds."
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            saveMutation.mutate();
          }}
          className="space-y-4"
        >
          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">SKU *</label>
              <input
                required
                value={form.sku}
                onChange={(e) => setForm({ ...form, sku: e.target.value })}
                placeholder="SKU-ELC-999"
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm uppercase outline-none focus:border-teal-500"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Category *</label>
              <input
                required
                value={form.category}
                onChange={(e) => setForm({ ...form, category: e.target.value })}
                placeholder="Electronics"
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Product Name *</label>
            <input
              required
              value={form.name}
              onChange={(e) => setForm({ ...form, name: e.target.value })}
              placeholder="Wireless Barcode Scanner"
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
          </div>

          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Description</label>
            <textarea
              rows={2}
              value={form.description}
              onChange={(e) => setForm({ ...form, description: e.target.value })}
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
          </div>

          <div className="grid gap-4 sm:grid-cols-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Unit Price ($) *</label>
              <input
                required
                type="number"
                step="0.01"
                min="0"
                value={form.unit_price}
                onChange={(e) => setForm({ ...form, unit_price: e.target.value })}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Reorder Threshold *</label>
              <input
                required
                type="number"
                min="0"
                value={form.reorder_threshold}
                onChange={(e) => setForm({ ...form, reorder_threshold: e.target.value })}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Target Stock *</label>
              <input
                required
                type="number"
                min="0"
                value={form.target_stock}
                onChange={(e) => setForm({ ...form, target_stock: e.target.value })}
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
              disabled={saveMutation.isPending}
              className="rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
            >
              {saveMutation.isPending ? 'Saving...' : editing ? 'Save changes' : 'Create product'}
            </button>
          </div>
        </form>
      </Modal>
    </div>
  );
};

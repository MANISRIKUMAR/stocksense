import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { Plus, MapPin, Store as StoreIcon, ArrowRight, Pencil, Trash2 } from 'lucide-react';
import { api } from '../lib/api';
import { formatNumber } from '../lib/format';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import type { StoreWithStats } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { Modal } from '../components/ui/Modal';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

export const StoresPage: React.FC = () => {
  const { isAdmin } = useAuth();
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<StoreWithStats | null>(null);
  const [name, setName] = useState('');
  const [location, setLocation] = useState('');

  const { data: stores, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const saveMutation = useMutation({
    mutationFn: () =>
      editing
        ? api.put(`/api/stores/${editing.id}`, { name: name.trim(), location: location.trim() })
        : api.post('/api/stores', { name: name.trim(), location: location.trim() }),
    onSuccess: () => {
      success(editing ? 'Store updated' : 'Store created');
      setModalOpen(false);
      setEditing(null);
      setName('');
      setLocation('');
      void queryClient.invalidateQueries({ queryKey: ['stores'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Failed to save store', err instanceof Error ? err.message : undefined),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => api.delete(`/api/stores/${id}`),
    onSuccess: () => {
      success('Store deleted');
      void queryClient.invalidateQueries({ queryKey: ['stores'] });
      void queryClient.invalidateQueries({ queryKey: ['dashboard-summary'] });
    },
    onError: (err) => toastError('Failed to delete store', err instanceof Error ? err.message : undefined),
  });

  const openCreate = () => {
    setEditing(null);
    setName('');
    setLocation('');
    setModalOpen(true);
  };

  const openEdit = (s: StoreWithStats) => {
    setEditing(s);
    setName(s.name);
    setLocation(s.location);
    setModalOpen(true);
  };

  return (
    <div>
      <PageHeader
        title="Stores & Locations"
        description={
          isAdmin
            ? 'Manage all retail locations across your network.'
            : 'Stores assigned to your account.'
        }
        actions={
          isAdmin && (
            <button
              type="button"
              onClick={openCreate}
              className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
            >
              <Plus className="h-4 w-4" />
              Add store
            </button>
          )
        }
      />

      {isLoading ? (
        <LoadingSpinner label="Loading stores..." />
      ) : isError ? (
        <ErrorBanner
          message={error instanceof Error ? error.message : 'Failed to load stores'}
          onRetry={() => void refetch()}
        />
      ) : !stores || stores.length === 0 ? (
        <div className="rounded-xl border border-slate-200/80 bg-white shadow-xs">
          <EmptyState
            title="No stores available"
            description={
              isAdmin
                ? 'Create your first store location to start tracking inventory.'
                : 'Ask an administrator to assign you to one or more store locations.'
            }
          />
        </div>
      ) : (
        <div className="grid gap-5 md:grid-cols-2 xl:grid-cols-3">
          {stores.map((store) => (
            <article
              key={store.id}
              className="flex flex-col justify-between rounded-xl border border-slate-200/80 bg-white p-5 shadow-xs transition hover:shadow-sm"
            >
              <div>
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-3">
                    <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-teal-50 text-teal-600">
                      <StoreIcon className="h-5 w-5" />
                    </div>
                    <div>
                      <h2 className="text-base font-semibold text-slate-900">{store.name}</h2>
                      <p className="mt-0.5 flex items-center gap-1 text-xs text-slate-500">
                        <MapPin className="h-3.5 w-3.5" />
                        {store.location}
                      </p>
                    </div>
                  </div>
                  {isAdmin && (
                    <div className="flex gap-1">
                      <button
                        type="button"
                        onClick={() => openEdit(store)}
                        className="rounded-md p-1.5 text-slate-400 hover:bg-slate-100 hover:text-indigo-600"
                        aria-label={`Edit ${store.name}`}
                      >
                        <Pencil className="h-4 w-4" />
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          if (window.confirm(`Delete store "${store.name}" and its stock records?`)) {
                            deleteMutation.mutate(store.id);
                          }
                        }}
                        className="rounded-md p-1.5 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                        aria-label={`Delete ${store.name}`}
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  )}
                </div>

                <div className="mt-5 grid grid-cols-3 gap-2 rounded-lg bg-slate-50 p-3 text-center">
                  <div>
                    <p className="tabular-nums text-lg font-semibold text-slate-900">
                      {formatNumber(store.total_units)}
                    </p>
                    <p className="text-[11px] font-medium text-slate-500">Total Units</p>
                  </div>
                  <div>
                    <p className="tabular-nums text-lg font-semibold text-slate-900">
                      {formatNumber(store.product_count)}
                    </p>
                    <p className="text-[11px] font-medium text-slate-500">SKUs</p>
                  </div>
                  <div>
                    <p
                      className={`tabular-nums text-lg font-semibold ${
                        store.low_stock_count > 0 ? 'text-rose-600' : 'text-emerald-600'
                      }`}
                    >
                      {formatNumber(store.low_stock_count)}
                    </p>
                    <p className="text-[11px] font-medium text-slate-500">Low Stock</p>
                  </div>
                </div>
              </div>

              <div className="mt-4 flex items-center justify-end border-t border-slate-100 pt-3">
                <Link
                  to={`/inventory?store_id=${store.id}`}
                  className="inline-flex items-center gap-1.5 text-xs font-semibold text-teal-700 hover:text-teal-800"
                >
                  Inspect store inventory
                  <ArrowRight className="h-3.5 w-3.5" />
                </Link>
              </div>
            </article>
          ))}
        </div>
      )}

      <Modal
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        title={editing ? 'Edit Store' : 'Add Store Location'}
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            saveMutation.mutate();
          }}
          className="space-y-4"
        >
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Store Name *</label>
            <input
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Downtown Flagship"
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Location / Address *</label>
            <input
              required
              value={location}
              onChange={(e) => setLocation(e.target.value)}
              placeholder="120 Market St, San Francisco, CA"
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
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
              {saveMutation.isPending ? 'Saving...' : editing ? 'Save changes' : 'Create store'}
            </button>
          </div>
        </form>
      </Modal>
    </div>
  );
};

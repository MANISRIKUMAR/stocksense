import React, { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, Trash2, Store as StoreIcon } from 'lucide-react';
import { api } from '../lib/api';
import { formatDateTime } from '../lib/format';
import { useAuth } from '../context/AuthContext';
import { useToast } from '../context/ToastContext';
import type { StoreWithStats, UserRole, UserWithStores } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { StatusBadge } from '../components/ui/StatusBadge';
import { Modal } from '../components/ui/Modal';
import { ErrorBanner, LoadingSpinner } from '../components/ui/States';

export const UsersPage: React.FC = () => {
  const { user: currentUser } = useAuth();
  const { success, error: toastError } = useToast();
  const queryClient = useQueryClient();

  const [createOpen, setCreateOpen] = useState(false);
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [role, setRole] = useState<UserRole>('STORE_MANAGER');
  const [selectedStoreIds, setSelectedStoreIds] = useState<string[]>([]);

  const [assignTarget, setAssignTarget] = useState<UserWithStores | null>(null);
  const [assignStoreIds, setAssignStoreIds] = useState<string[]>([]);

  const { data: users, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['users'],
    queryFn: () => api.get<UserWithStores[]>('/api/users'),
  });

  const { data: stores } = useQuery({
    queryKey: ['stores'],
    queryFn: () => api.get<StoreWithStats[]>('/api/stores'),
  });

  const createMutation = useMutation({
    mutationFn: () =>
      api.post('/api/users', {
        name: name.trim(),
        email: email.trim(),
        password,
        role,
        store_ids: role === 'STORE_MANAGER' ? selectedStoreIds : [],
      }),
    onSuccess: () => {
      success('User created');
      setCreateOpen(false);
      setName('');
      setEmail('');
      setPassword('');
      setSelectedStoreIds([]);
      void queryClient.invalidateQueries({ queryKey: ['users'] });
    },
    onError: (err) => toastError('Create user failed', err instanceof Error ? err.message : undefined),
  });

  const roleMutation = useMutation({
    mutationFn: ({ id, nextRole }: { id: string; nextRole: UserRole }) =>
      api.put(`/api/users/${id}/role`, { role: nextRole }),
    onSuccess: () => {
      success('Role updated');
      void queryClient.invalidateQueries({ queryKey: ['users'] });
    },
    onError: (err) => toastError('Role update failed', err instanceof Error ? err.message : undefined),
  });

  const assignMutation = useMutation({
    mutationFn: () =>
      api.put(`/api/users/${assignTarget!.id}/stores`, { store_ids: assignStoreIds }),
    onSuccess: () => {
      success('Store assignments updated');
      setAssignTarget(null);
      void queryClient.invalidateQueries({ queryKey: ['users'] });
    },
    onError: (err) => toastError('Assignment failed', err instanceof Error ? err.message : undefined),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) => api.delete(`/api/users/${id}`),
    onSuccess: () => {
      success('User deleted');
      void queryClient.invalidateQueries({ queryKey: ['users'] });
    },
    onError: (err) => toastError('Delete failed', err instanceof Error ? err.message : undefined),
  });

  const toggleId = (list: string[], id: string, setter: (next: string[]) => void) => {
    setter(list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);
  };

  return (
    <div>
      <PageHeader
        title="User Management"
        description="Manage administrator and store manager accounts and their store access."
        actions={
          <button
            type="button"
            onClick={() => setCreateOpen(true)}
            className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800"
          >
            <Plus className="h-4 w-4" />
            Add user
          </button>
        }
      />

      <div className="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-xs">
        {isLoading ? (
          <LoadingSpinner label="Loading users..." />
        ) : isError ? (
          <div className="p-4">
            <ErrorBanner
              message={error instanceof Error ? error.message : 'Failed to load users'}
              onRetry={() => void refetch()}
            />
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead className="border-b border-slate-100 bg-slate-50/80 text-xs font-semibold uppercase tracking-wider text-slate-500">
                <tr>
                  <th className="px-4 py-3">User</th>
                  <th className="px-4 py-3">Role</th>
                  <th className="px-4 py-3">Assigned Stores</th>
                  <th className="px-4 py-3">Created</th>
                  <th className="px-4 py-3 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {(users ?? []).map((u) => (
                  <tr key={u.id} className="hover:bg-slate-50/60">
                    <td className="px-4 py-3">
                      <p className="font-medium text-slate-900">{u.name}</p>
                      <p className="text-xs text-slate-500">{u.email}</p>
                    </td>
                    <td className="px-4 py-3">
                      <select
                        value={u.role}
                        disabled={u.id === currentUser?.id}
                        onChange={(e) =>
                          roleMutation.mutate({ id: u.id, nextRole: e.target.value as UserRole })
                        }
                        className="rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 disabled:opacity-60"
                      >
                        <option value="ADMIN">ADMIN</option>
                        <option value="STORE_MANAGER">STORE_MANAGER</option>
                      </select>
                    </td>
                    <td className="px-4 py-3">
                      {u.role === 'ADMIN' ? (
                        <StatusBadge status="ALL STORES" tone="indigo" />
                      ) : u.assigned_store_names.length === 0 ? (
                        <span className="text-xs text-slate-400">None assigned</span>
                      ) : (
                        <div className="flex flex-wrap gap-1">
                          {u.assigned_store_names.map((sn) => (
                            <span
                              key={sn}
                              className="rounded-md bg-slate-100 px-2 py-0.5 text-xs text-slate-700"
                            >
                              {sn}
                            </span>
                          ))}
                        </div>
                      )}
                    </td>
                    <td className="whitespace-nowrap px-4 py-3 text-xs text-slate-500">
                      {formatDateTime(u.created_at)}
                    </td>
                    <td className="px-4 py-3 text-right">
                      <div className="inline-flex items-center gap-1.5">
                        {u.role === 'STORE_MANAGER' && (
                          <button
                            type="button"
                            onClick={() => {
                              setAssignTarget(u);
                              setAssignStoreIds(u.assigned_store_ids);
                            }}
                            className="inline-flex items-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100"
                          >
                            <StoreIcon className="h-3.5 w-3.5" />
                            Stores
                          </button>
                        )}
                        {u.id !== currentUser?.id && (
                          <button
                            type="button"
                            onClick={() => {
                              if (window.confirm(`Delete user "${u.email}"?`)) {
                                deleteMutation.mutate(u.id);
                              }
                            }}
                            className="rounded-md p-1.5 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                            aria-label={`Delete ${u.email}`}
                          >
                            <Trash2 className="h-4 w-4" />
                          </button>
                        )}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Create User Modal */}
      <Modal open={createOpen} onClose={() => setCreateOpen(false)} title="Create User Account">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            createMutation.mutate();
          }}
          className="space-y-4"
        >
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Full Name *</label>
            <input
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-slate-700">Email *</label>
            <input
              required
              type="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
            />
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Password *</label>
              <input
                required
                type="password"
                minLength={8}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm outline-none focus:border-teal-500"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Role *</label>
              <select
                value={role}
                onChange={(e) => setRole(e.target.value as UserRole)}
                className="w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm outline-none focus:border-teal-500"
              >
                <option value="STORE_MANAGER">STORE_MANAGER</option>
                <option value="ADMIN">ADMIN</option>
              </select>
            </div>
          </div>

          {role === 'STORE_MANAGER' && stores && stores.length > 0 && (
            <div>
              <label className="mb-2 block text-xs font-medium text-slate-700">Assign Stores</label>
              <div className="max-h-40 space-y-1.5 overflow-y-auto rounded-lg border border-slate-200 p-3">
                {stores.map((s) => (
                  <label key={s.id} className="flex cursor-pointer items-center gap-2 text-sm text-slate-700">
                    <input
                      type="checkbox"
                      checked={selectedStoreIds.includes(s.id)}
                      onChange={() => toggleId(selectedStoreIds, s.id, setSelectedStoreIds)}
                      className="h-4 w-4 rounded border-slate-300 text-teal-600"
                    />
                    {s.name} <span className="text-xs text-slate-400">({s.location})</span>
                  </label>
                ))}
              </div>
            </div>
          )}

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
              {createMutation.isPending ? 'Creating...' : 'Create user'}
            </button>
          </div>
        </form>
      </Modal>

      {/* Assign Stores Modal */}
      <Modal
        open={Boolean(assignTarget)}
        onClose={() => setAssignTarget(null)}
        title={`Assign Stores — ${assignTarget?.name ?? ''}`}
        size="sm"
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            assignMutation.mutate();
          }}
          className="space-y-4"
        >
          <div className="space-y-2 rounded-lg border border-slate-200 p-3">
            {(stores ?? []).map((s) => (
              <label key={s.id} className="flex cursor-pointer items-center gap-2 text-sm text-slate-700">
                <input
                  type="checkbox"
                  checked={assignStoreIds.includes(s.id)}
                  onChange={() => toggleId(assignStoreIds, s.id, setAssignStoreIds)}
                  className="h-4 w-4 rounded border-slate-300 text-teal-600"
                />
                {s.name}
              </label>
            ))}
          </div>
          <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
            <button
              type="button"
              onClick={() => setAssignTarget(null)}
              className="rounded-lg border border-slate-200 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={assignMutation.isPending}
              className="rounded-lg bg-[#0B1220] px-4 py-2 text-sm font-medium text-white hover:bg-slate-800 disabled:opacity-60"
            >
              Save assignments
            </button>
          </div>
        </form>
      </Modal>
    </div>
  );
};

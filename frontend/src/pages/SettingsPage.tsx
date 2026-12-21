import React from 'react';
import { useQuery } from '@tanstack/react-query';
import { Shield, Server, Sparkles, UserCircle2 } from 'lucide-react';
import { api } from '../lib/api';
import { useAuth } from '../context/AuthContext';
import type { AiStatusResponse } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { StatusBadge } from '../components/ui/StatusBadge';

export const SettingsPage: React.FC = () => {
  const { user } = useAuth();

  const { data: health } = useQuery({
    queryKey: ['health'],
    queryFn: () => api.get<{ status: string; service: string; database: string }>('/api/health'),
  });

  const { data: aiStatus } = useQuery({
    queryKey: ['ai-status'],
    queryFn: () => api.get<AiStatusResponse>('/api/ai/status'),
  });

  return (
    <div>
      <PageHeader
        title="Settings & System Status"
        description="Review your account profile, access scope, API health, and AI provider configuration."
      />

      <div className="grid gap-6 lg:grid-cols-2">
        <section className="rounded-xl border border-slate-200/80 bg-white p-6 shadow-xs">
          <div className="mb-4 flex items-center gap-2.5">
            <UserCircle2 className="h-5 w-5 text-teal-600" />
            <h2 className="text-base font-semibold text-slate-900">Account Profile</h2>
          </div>
          <dl className="space-y-3 text-sm">
            <div className="flex justify-between border-b border-slate-100 pb-2.5">
              <dt className="text-slate-500">Full Name</dt>
              <dd className="font-medium text-slate-900">{user?.name}</dd>
            </div>
            <div className="flex justify-between border-b border-slate-100 pb-2.5">
              <dt className="text-slate-500">Email</dt>
              <dd className="font-medium text-slate-900">{user?.email}</dd>
            </div>
            <div className="flex items-center justify-between border-b border-slate-100 pb-2.5">
              <dt className="text-slate-500">Role</dt>
              <dd>{user && <StatusBadge status={user.role} />}</dd>
            </div>
            <div className="flex items-start justify-between">
              <dt className="text-slate-500">Store Scope</dt>
              <dd className="text-right font-medium text-slate-900">
                {user?.role === 'ADMIN'
                  ? 'All stores (Full access)'
                  : user?.assigned_store_names.length
                  ? user.assigned_store_names.join(', ')
                  : 'No stores assigned'}
              </dd>
            </div>
          </dl>
        </section>

        <section className="rounded-xl border border-slate-200/80 bg-white p-6 shadow-xs">
          <div className="mb-4 flex items-center gap-2.5">
            <Server className="h-5 w-5 text-indigo-600" />
            <h2 className="text-base font-semibold text-slate-900">Backend &amp; Database</h2>
          </div>
          <dl className="space-y-3 text-sm">
            <div className="flex items-center justify-between border-b border-slate-100 pb-2.5">
              <dt className="text-slate-500">API Status</dt>
              <dd>
                <StatusBadge
                  status={health?.status === 'ok' ? 'ONLINE' : 'CHECKING'}
                  tone={health?.status === 'ok' ? 'emerald' : 'amber'}
                />
              </dd>
            </div>
            <div className="flex items-center justify-between border-b border-slate-100 pb-2.5">
              <dt className="text-slate-500">PostgreSQL</dt>
              <dd className="font-medium text-slate-900">{health?.database ?? 'Unknown'}</dd>
            </div>
            <div className="flex items-center justify-between">
              <dt className="text-slate-500">Authentication</dt>
              <dd className="font-medium text-slate-900">JWT (HS256) + Argon2id</dd>
            </div>
          </dl>
        </section>

        <section className="rounded-xl border border-slate-200/80 bg-white p-6 shadow-xs lg:col-span-2">
          <div className="mb-4 flex items-center gap-2.5">
            <Sparkles className="h-5 w-5 text-teal-600" />
            <h2 className="text-base font-semibold text-slate-900">AI Assistant Configuration</h2>
          </div>
          <div className="grid gap-4 sm:grid-cols-3">
            <div className="rounded-lg bg-slate-50 p-4">
              <p className="text-xs text-slate-500">Active Mode</p>
              <div className="mt-1.5">
                <StatusBadge
                  status={aiStatus?.mode === 'llm' ? 'LLM PROVIDER' : 'RULE-BASED FALLBACK'}
                  tone={aiStatus?.mode === 'llm' ? 'emerald' : 'indigo'}
                />
              </div>
            </div>
            <div className="rounded-lg bg-slate-50 p-4">
              <p className="text-xs text-slate-500">Provider</p>
              <p className="mt-1 text-sm font-semibold text-slate-900">
                {aiStatus?.provider ?? 'Loading...'}
              </p>
            </div>
            <div className="rounded-lg bg-slate-50 p-4">
              <p className="text-xs text-slate-500">Configured Model</p>
              <p className="mt-1 text-sm font-semibold text-slate-900">
                {aiStatus?.model ?? 'N/A (no API key set)'}
              </p>
            </div>
          </div>

          <div className="mt-4 flex items-start gap-2.5 rounded-lg border border-emerald-200 bg-emerald-50/70 p-3.5 text-xs text-emerald-900">
            <Shield className="mt-0.5 h-4 w-4 shrink-0 text-emerald-700" />
            <p>
              API keys and secrets are strictly read from backend environment variables (
              <code>AI_API_KEY</code>, <code>JWT_SECRET</code>, <code>DATABASE_URL</code>) and are
              never returned to the browser or shared with the language model.
            </p>
          </div>
        </section>
      </div>
    </div>
  );
};

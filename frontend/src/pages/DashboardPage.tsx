import React from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import {
  Package,
  Store,
  Boxes,
  AlertTriangle,
  ShoppingCart,
  DollarSign,
  RefreshCw,
  Sparkles,
} from 'lucide-react';
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  Legend,
} from 'recharts';
import { api } from '../lib/api';
import { formatCurrency, formatNumber, formatShortDate, toNumber } from '../lib/format';
import type { DashboardSummary } from '../types/api';
import { PageHeader } from '../components/ui/PageHeader';
import { KpiCard } from '../components/ui/KpiCard';
import { EmptyState, ErrorBanner, LoadingSpinner } from '../components/ui/States';

export const DashboardPage: React.FC = () => {
  const { data, isLoading, isError, error, refetch } = useQuery({
    queryKey: ['dashboard-summary'],
    queryFn: () => api.get<DashboardSummary>('/api/dashboard/summary'),
  });

  if (isLoading) {
    return <LoadingSpinner label="Loading live inventory analytics..." />;
  }

  if (isError || !data) {
    return (
      <ErrorBanner
        message={error instanceof Error ? error.message : 'Failed to load dashboard summary'}
        onRetry={() => void refetch()}
      />
    );
  }

  const categoryChartData = data.inventory_by_category.map((c) => ({
    category: c.category,
    units: c.units,
    valuation: toNumber(c.valuation),
  }));

  const movementChartData = data.movement_trends.map((m) => ({
    date: formatShortDate(m.date),
    stockIn: m.stock_in,
    stockOut: m.stock_out,
    adjustments: m.adjustments,
  }));

  const poTrendData = data.purchase_order_trends.map((p) => ({
    date: formatShortDate(p.date),
    orders: p.order_count,
    amount: toNumber(p.total_amount),
  }));

  return (
    <div>
      <PageHeader
        title="Operations Dashboard"
        description="Real-time inventory health, stock movements, and replenishment activity."
        actions={
          <>
            <Link
              to="/replenishment"
              className="inline-flex items-center gap-2 rounded-lg border border-slate-200 bg-white px-3.5 py-2 text-sm font-medium text-slate-700 shadow-xs transition hover:bg-slate-50"
            >
              <RefreshCw className="h-4 w-4 text-teal-600" />
              Replenishment ({data.pending_replenishment_suggestions})
            </Link>
            <Link
              to="/assistant"
              className="inline-flex items-center gap-2 rounded-lg bg-[#0B1220] px-3.5 py-2 text-sm font-medium text-white shadow-xs transition hover:bg-slate-800"
            >
              <Sparkles className="h-4 w-4 text-teal-400" />
              Ask AI Assistant
            </Link>
          </>
        }
      />

      {/* 6 KPI Cards */}
      <div className="mb-6 grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        <KpiCard
          label="Inventory Valuation"
          value={formatCurrency(data.inventory_valuation)}
          subtitle="Live retail stock value across accessible stores"
          icon={DollarSign}
          accent="emerald"
        />
        <KpiCard
          label="Total Inventory Units"
          value={formatNumber(data.total_inventory_units)}
          subtitle={`Distributed across ${data.total_stores} store(s)`}
          icon={Boxes}
          accent="teal"
        />
        <KpiCard
          label="Low-Stock Products"
          value={formatNumber(data.low_stock_products)}
          subtitle={`${data.pending_replenishment_suggestions} pending replenishment suggestion(s)`}
          icon={AlertTriangle}
          accent={data.low_stock_products > 0 ? 'rose' : 'emerald'}
        />
        <KpiCard
          label="Total Products"
          value={formatNumber(data.total_products)}
          subtitle="Unique SKUs in catalog"
          icon={Package}
          accent="indigo"
        />
        <KpiCard
          label="Total Stores"
          value={formatNumber(data.total_stores)}
          subtitle="Active retail locations in your scope"
          icon={Store}
          accent="slate"
        />
        <KpiCard
          label="Pending Purchase Orders"
          value={formatNumber(data.pending_purchase_orders)}
          subtitle="Draft, pending, approved, or ordered"
          icon={ShoppingCart}
          accent="amber"
        />
      </div>

      {/* 4 Charts Grid */}
      <div className="grid gap-6 lg:grid-cols-2">
        {/* Inventory by Category */}
        <section className="rounded-xl border border-slate-200/80 bg-white p-5 shadow-xs">
          <div className="mb-4">
            <h2 className="text-sm font-semibold text-slate-900">Inventory Valuation by Category</h2>
            <p className="text-xs text-slate-500">Current dollar value of stocked units per category</p>
          </div>
          {categoryChartData.length === 0 ? (
            <EmptyState title="No category data" description="Add products and stock levels to populate this chart." />
          ) : (
            <div className="h-72 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={categoryChartData} margin={{ top: 8, right: 12, left: 0, bottom: 4 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" vertical={false} />
                  <XAxis dataKey="category" tick={{ fontSize: 12, fill: '#64748b' }} axisLine={false} tickLine={false} />
                  <YAxis
                    tick={{ fontSize: 12, fill: '#64748b' }}
                    axisLine={false}
                    tickLine={false}
                    tickFormatter={(v) => `$${v}`}
                  />
                  <Tooltip
                    formatter={(value: number, name: string) =>
                      name === 'valuation' ? [formatCurrency(value), 'Valuation'] : [formatNumber(value), 'Units']
                    }
                    contentStyle={{ borderRadius: 10, borderColor: '#e2e8f0', fontSize: 12 }}
                  />
                  <Legend wrapperStyle={{ fontSize: 12 }} />
                  <Bar dataKey="valuation" name="Valuation ($)" fill="#0d9488" radius={[6, 6, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          )}
        </section>

        {/* Stock Movement Trends */}
        <section className="rounded-xl border border-slate-200/80 bg-white p-5 shadow-xs">
          <div className="mb-4">
            <h2 className="text-sm font-semibold text-slate-900">Stock Movement Trends</h2>
            <p className="text-xs text-slate-500">Inbound, outbound, and adjusted units over the past 30 days</p>
          </div>
          {movementChartData.length === 0 ? (
            <EmptyState title="No recent movements" description="Record stock movements to see daily trends." />
          ) : (
            <div className="h-72 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart data={movementChartData} margin={{ top: 8, right: 12, left: 0, bottom: 4 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" vertical={false} />
                  <XAxis dataKey="date" tick={{ fontSize: 12, fill: '#64748b' }} axisLine={false} tickLine={false} />
                  <YAxis tick={{ fontSize: 12, fill: '#64748b' }} axisLine={false} tickLine={false} />
                  <Tooltip contentStyle={{ borderRadius: 10, borderColor: '#e2e8f0', fontSize: 12 }} />
                  <Legend wrapperStyle={{ fontSize: 12 }} />
                  <Area
                    type="monotone"
                    dataKey="stockIn"
                    name="Stock In"
                    stroke="#0d9488"
                    fill="#0d9488"
                    fillOpacity={0.14}
                    strokeWidth={2}
                  />
                  <Area
                    type="monotone"
                    dataKey="stockOut"
                    name="Stock Out"
                    stroke="#e11d48"
                    fill="#e11d48"
                    fillOpacity={0.1}
                    strokeWidth={2}
                  />
                  <Area
                    type="monotone"
                    dataKey="adjustments"
                    name="Adjustments"
                    stroke="#d97706"
                    fill="#d97706"
                    fillOpacity={0.08}
                    strokeWidth={1.5}
                  />
                </AreaChart>
              </ResponsiveContainer>
            </div>
          )}
        </section>

        {/* Low-Stock Distribution by Store */}
        <section className="rounded-xl border border-slate-200/80 bg-white p-5 shadow-xs">
          <div className="mb-4">
            <h2 className="text-sm font-semibold text-slate-900">Low-Stock Distribution by Store</h2>
            <p className="text-xs text-slate-500">Count of SKUs currently below reorder threshold per location</p>
          </div>
          {data.low_stock_by_store.length === 0 ? (
            <EmptyState title="No store data" description="Create stores and assign inventory to view distribution." />
          ) : (
            <div className="h-72 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={data.low_stock_by_store} margin={{ top: 8, right: 12, left: 0, bottom: 4 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" vertical={false} />
                  <XAxis dataKey="store_name" tick={{ fontSize: 12, fill: '#64748b' }} axisLine={false} tickLine={false} />
                  <YAxis allowDecimals={false} tick={{ fontSize: 12, fill: '#64748b' }} axisLine={false} tickLine={false} />
                  <Tooltip contentStyle={{ borderRadius: 10, borderColor: '#e2e8f0', fontSize: 12 }} />
                  <Legend wrapperStyle={{ fontSize: 12 }} />
                  <Bar
                    dataKey="low_stock_count"
                    name="Low-Stock SKUs"
                    fill="#e11d48"
                    radius={[6, 6, 0, 0]}
                  />
                </BarChart>
              </ResponsiveContainer>
            </div>
          )}
        </section>

        {/* Purchase Order Trends */}
        <section className="rounded-xl border border-slate-200/80 bg-white p-5 shadow-xs">
          <div className="mb-4">
            <h2 className="text-sm font-semibold text-slate-900">Purchase Order Trends</h2>
            <p className="text-xs text-slate-500">Total purchase order value created over the past 30 days</p>
          </div>
          {poTrendData.length === 0 ? (
            <EmptyState title="No recent purchase orders" description="Create a purchase order to visualize procurement spend." />
          ) : (
            <div className="h-72 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={poTrendData} margin={{ top: 8, right: 12, left: 0, bottom: 4 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" vertical={false} />
                  <XAxis dataKey="date" tick={{ fontSize: 12, fill: '#64748b' }} axisLine={false} tickLine={false} />
                  <YAxis
                    tick={{ fontSize: 12, fill: '#64748b' }}
                    axisLine={false}
                    tickLine={false}
                    tickFormatter={(v) => `$${v}`}
                  />
                  <Tooltip
                    formatter={(value: number, name: string) =>
                      name === 'amount' ? [formatCurrency(value), 'Order Total'] : [value, 'Orders']
                    }
                    contentStyle={{ borderRadius: 10, borderColor: '#e2e8f0', fontSize: 12 }}
                  />
                  <Legend wrapperStyle={{ fontSize: 12 }} />
                  <Bar dataKey="amount" name="Order Value ($)" fill="#4f46e5" radius={[6, 6, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          )}
        </section>
      </div>
    </div>
  );
};

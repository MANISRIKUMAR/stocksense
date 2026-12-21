import React, { useState } from 'react';
import { NavLink, Outlet, useNavigate } from 'react-router-dom';
import {
  LayoutDashboard,
  Package,
  Store,
  Boxes,
  ArrowLeftRight,
  AlertTriangle,
  Sparkles,
  RefreshCw,
  ShoppingCart,
  Users,
  Settings,
  LogOut,
  Menu,
  X,
  TrendingUp,
} from 'lucide-react';
import { useAuth } from '../../context/AuthContext';
import { cn } from '../../lib/format';
import { StatusBadge } from '../ui/StatusBadge';

interface NavItem {
  label: string;
  to: string;
  icon: React.FC<{ className?: string }>;
  adminOnly?: boolean;
}

const navGroups: Array<{ label: string; items: NavItem[] }> = [
  {
    label: 'Overview',
    items: [
      { label: 'Dashboard', to: '/', icon: LayoutDashboard },
      { label: 'AI Assistant', to: '/assistant', icon: Sparkles },
    ],
  },
  {
    label: 'Catalog & Network',
    items: [
      { label: 'Products', to: '/products', icon: Package },
      { label: 'Stores', to: '/stores', icon: Store },
      { label: 'Inventory', to: '/inventory', icon: Boxes },
      { label: 'Stock Movements', to: '/movements', icon: ArrowLeftRight },
    ],
  },
  {
    label: 'Replenishment',
    items: [
      { label: 'Low Stock Alerts', to: '/low-stock', icon: AlertTriangle },
      { label: 'Replenishment', to: '/replenishment', icon: RefreshCw },
      { label: 'Purchase Orders', to: '/purchase-orders', icon: ShoppingCart },
    ],
  },
  {
    label: 'Administration',
    items: [
      { label: 'User Management', to: '/users', icon: Users, adminOnly: true },
      { label: 'Settings', to: '/settings', icon: Settings },
    ],
  },
];

export const AppLayout: React.FC = () => {
  const { user, isAdmin, logout } = useAuth();
  const navigate = useNavigate();
  const [sidebarOpen, setSidebarOpen] = useState(false);

  const handleLogout = async () => {
    await logout();
    navigate('/login', { replace: true });
  };

  const renderSidebarContent = () => (
    <div className="flex h-full flex-col bg-[#0B1220] text-slate-300">
      <div className="flex h-16 items-center justify-between border-b border-slate-800/80 px-5">
        <NavLink
          to="/"
          onClick={() => setSidebarOpen(false)}
          className="flex items-center gap-2.5 text-white"
        >
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-teal-500/20 text-teal-400 ring-1 ring-inset ring-teal-500/30">
            <TrendingUp className="h-4 w-4" />
          </div>
          <span className="text-base font-semibold tracking-tight">StockSense</span>
        </NavLink>
        <button
          type="button"
          onClick={() => setSidebarOpen(false)}
          className="rounded-md p-1 text-slate-400 hover:bg-slate-800 hover:text-white lg:hidden"
          aria-label="Close navigation menu"
        >
          <X className="h-5 w-5" />
        </button>
      </div>

      <nav className="flex-1 space-y-6 overflow-y-auto px-3 py-5">
        {navGroups.map((group) => {
          const visibleItems = group.items.filter((item) => !item.adminOnly || isAdmin);
          if (visibleItems.length === 0) return null;
          return (
            <div key={group.label}>
              <p className="mb-2 px-3 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                {group.label}
              </p>
              <div className="space-y-0.5">
                {visibleItems.map((item) => {
                  const Icon = item.icon;
                  return (
                    <NavLink
                      key={item.to}
                      to={item.to}
                      end={item.to === '/'}
                      onClick={() => setSidebarOpen(false)}
                      className={({ isActive }) =>
                        cn(
                          'flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition-colors',
                          isActive
                            ? 'bg-teal-500/15 text-teal-300 ring-1 ring-inset ring-teal-500/25'
                            : 'text-slate-300 hover:bg-slate-800/70 hover:text-white'
                        )
                      }
                    >
                      <Icon className="h-4 w-4 shrink-0" />
                      <span className="truncate">{item.label}</span>
                    </NavLink>
                  );
                })}
              </div>
            </div>
          );
        })}
      </nav>

      <div className="border-t border-slate-800/80 p-3">
        <div className="mb-2 rounded-lg bg-slate-900/80 px-3 py-2.5">
          <p className="truncate text-sm font-medium text-white">{user?.name}</p>
          <p className="truncate text-xs text-slate-400">{user?.email}</p>
          <div className="mt-2">
            <span className="inline-flex items-center rounded-md bg-slate-800 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-teal-300">
              {user?.role === 'ADMIN' ? 'Administrator' : 'Store Manager'}
            </span>
          </div>
        </div>
        <button
          type="button"
          onClick={handleLogout}
          className="flex w-full items-center justify-center gap-2 rounded-lg px-3 py-2 text-sm font-medium text-slate-300 transition-colors hover:bg-rose-500/10 hover:text-rose-300"
        >
          <LogOut className="h-4 w-4" />
          Sign out
        </button>
      </div>
    </div>
  );

  return (
    <div className="flex min-h-screen bg-slate-50">
      {/* Desktop Sidebar */}
      <aside className="fixed inset-y-0 left-0 z-30 hidden w-64 lg:block">
        {renderSidebarContent()}
      </aside>

      {/* Mobile Drawer */}
      {sidebarOpen && (
        <div className="fixed inset-0 z-40 flex lg:hidden">
          <div
            className="fixed inset-0 bg-slate-900/50 backdrop-blur-[1px]"
            onClick={() => setSidebarOpen(false)}
          />
          <aside className="relative z-50 w-64 max-w-[80vw]">{renderSidebarContent()}</aside>
        </div>
      )}

      {/* Main Content */}
      <div className="flex min-w-0 flex-1 flex-col lg:pl-64">
        <header className="sticky top-0 z-20 flex h-16 items-center justify-between border-b border-slate-200/80 bg-white/90 px-4 backdrop-blur-sm sm:px-6 lg:px-8">
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => setSidebarOpen(true)}
              className="rounded-lg p-2 text-slate-600 hover:bg-slate-100 lg:hidden"
              aria-label="Open navigation menu"
            >
              <Menu className="h-5 w-5" />
            </button>
            <div className="hidden text-xs font-medium text-slate-500 sm:block">
              {user?.role === 'ADMIN'
                ? 'Viewing all stores across organization'
                : `Scoped to ${user?.assigned_store_ids.length ?? 0} assigned store(s)`}
            </div>
          </div>

          <div className="flex items-center gap-3">
            {user && <StatusBadge status={user.role} />}
            <span className="hidden text-sm font-medium text-slate-700 sm:inline">
              {user?.name}
            </span>
          </div>
        </header>

        <main className="mx-auto w-full max-w-7xl flex-1 px-4 py-6 sm:px-6 lg:px-8">
          <Outlet />
        </main>
      </div>
    </div>
  );
};

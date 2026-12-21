import React from 'react';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { AuthProvider } from './context/AuthContext';
import { ToastProvider } from './context/ToastContext';
import { ProtectedRoute } from './components/layout/ProtectedRoute';
import { AppLayout } from './components/layout/AppLayout';
import { LoginPage } from './pages/LoginPage';
import { DashboardPage } from './pages/DashboardPage';
import { ProductsPage } from './pages/ProductsPage';
import { StoresPage } from './pages/StoresPage';
import { InventoryPage } from './pages/InventoryPage';
import { StockMovementsPage } from './pages/StockMovementsPage';
import { LowStockAlertsPage } from './pages/LowStockAlertsPage';
import { ReplenishmentPage } from './pages/ReplenishmentPage';
import { PurchaseOrdersPage } from './pages/PurchaseOrdersPage';
import { AiAssistantPage } from './pages/AiAssistantPage';
import { UsersPage } from './pages/UsersPage';
import { SettingsPage } from './pages/SettingsPage';

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 15_000,
      retry: 1,
      refetchOnWindowFocus: false,
    },
  },
});

export const App: React.FC = () => {
  return (
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <AuthProvider>
          <BrowserRouter>
            <Routes>
              <Route path="/login" element={<LoginPage />} />

              <Route element={<ProtectedRoute />}>
                <Route element={<AppLayout />}>
                  <Route path="/" element={<DashboardPage />} />
                  <Route path="/products" element={<ProductsPage />} />
                  <Route path="/stores" element={<StoresPage />} />
                  <Route path="/inventory" element={<InventoryPage />} />
                  <Route path="/movements" element={<StockMovementsPage />} />
                  <Route path="/low-stock" element={<LowStockAlertsPage />} />
                  <Route path="/replenishment" element={<ReplenishmentPage />} />
                  <Route path="/purchase-orders" element={<PurchaseOrdersPage />} />
                  <Route path="/assistant" element={<AiAssistantPage />} />
                  <Route path="/settings" element={<SettingsPage />} />

                  <Route element={<ProtectedRoute requireAdmin />}>
                    <Route path="/users" element={<UsersPage />} />
                  </Route>
                </Route>
              </Route>

              <Route path="*" element={<Navigate to="/" replace />} />
            </Routes>
          </BrowserRouter>
        </AuthProvider>
      </ToastProvider>
    </QueryClientProvider>
  );
};

export default App;

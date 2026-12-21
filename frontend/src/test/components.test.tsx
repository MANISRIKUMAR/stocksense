import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Package } from 'lucide-react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { MemoryRouter } from 'react-router-dom';
import { KpiCard } from '../components/ui/KpiCard';
import { StatusBadge } from '../components/ui/StatusBadge';
import { Pagination } from '../components/ui/Pagination';
import { ErrorBanner, EmptyState } from '../components/ui/States';
import { LoginPage } from '../pages/LoginPage';
import { AuthProvider } from '../context/AuthContext';
import { ToastProvider } from '../context/ToastContext';
import { formatCurrency, formatNumber, toNumber } from '../lib/format';
import { buildQueryString } from '../lib/api';

describe('format utilities', () => {
  it('formats currency strings and numbers reliably', () => {
    expect(formatCurrency('1234.5')).toBe('$1,234.50');
    expect(formatCurrency(99.9)).toBe('$99.90');
    expect(formatCurrency(null)).toBe('$0.00');
  });

  it('parses numbers safely and formats integers', () => {
    expect(toNumber('42.5')).toBe(42.5);
    expect(toNumber('not-a-number')).toBe(0);
    expect(formatNumber(12500)).toBe('12,500');
  });

  it('builds clean query strings skipping empty values', () => {
    expect(
      buildQueryString({ page: 2, search: 'scanner', empty: '', unset: undefined })
    ).toBe('?page=2&search=scanner');
  });
});

describe('reusable UI components', () => {
  it('renders KpiCard with label, value, and subtitle', () => {
    render(
      <KpiCard
        label="Total Products"
        value={142}
        subtitle="Unique SKUs"
        icon={Package}
        accent="indigo"
      />
    );
    expect(screen.getByText('Total Products')).toBeInTheDocument();
    expect(screen.getByText('142')).toBeInTheDocument();
    expect(screen.getByText('Unique SKUs')).toBeInTheDocument();
  });

  it('renders StatusBadge replacing underscores cleanly', () => {
    render(<StatusBadge status="STORE_MANAGER" />);
    expect(screen.getByText('STORE MANAGER')).toBeInTheDocument();
  });

  it('handles Pagination clicks and boundary disabled states', async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(
      <Pagination page={1} totalPages={3} total={30} limit={10} onPageChange={onPageChange} />
    );

    const prevBtn = screen.getByRole('button', { name: /prev/i });
    const nextBtn = screen.getByRole('button', { name: /next/i });

    expect(prevBtn).toBeDisabled();
    expect(nextBtn).not.toBeDisabled();

    await user.click(nextBtn);
    expect(onPageChange).toHaveBeenCalledWith(2);
  });

  it('renders ErrorBanner and invokes retry callback', async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn();
    render(<ErrorBanner message="Network timeout" onRetry={onRetry} />);

    expect(screen.getByRole('alert')).toHaveTextContent('Network timeout');
    await user.click(screen.getByRole('button', { name: /retry/i }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it('renders EmptyState', () => {
    render(<EmptyState title="No items" description="Add your first record." />);
    expect(screen.getByText('No items')).toBeInTheDocument();
    expect(screen.getByText('Add your first record.')).toBeInTheDocument();
  });
});

describe('LoginPage', () => {
  it('toggles between sign-in and register forms', async () => {
    const user = userEvent.setup();
    const qc = new QueryClient();
    render(
      <QueryClientProvider client={qc}>
        <ToastProvider>
          <AuthProvider>
            <MemoryRouter>
              <LoginPage />
            </MemoryRouter>
          </AuthProvider>
        </ToastProvider>
      </QueryClientProvider>
    );

    expect(screen.getByRole('heading', { name: /sign in to your account/i })).toBeInTheDocument();
    expect(screen.queryByLabelText(/full name/i)).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /register/i }));

    expect(
      screen.getByRole('heading', { name: /create a manager account/i })
    ).toBeInTheDocument();
    expect(screen.getByLabelText(/full name/i)).toBeInTheDocument();
  });
});

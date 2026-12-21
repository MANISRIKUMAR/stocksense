export type UserRole = 'ADMIN' | 'STORE_MANAGER';

export interface UserWithStores {
  id: string;
  name: string;
  email: string;
  role: UserRole;
  assigned_store_ids: string[];
  assigned_store_names: string[];
  created_at: string;
}

export interface AuthResponse {
  token: string;
  user: UserWithStores;
}

export interface PaginatedResponse<T> {
  items: T[];
  total: number;
  page: number;
  limit: number;
  total_pages: number;
}

export interface Product {
  id: string;
  sku: string;
  name: string;
  description: string;
  category: string;
  unit_price: string | number;
  reorder_threshold: number;
  target_stock: number;
  created_at: string;
  updated_at: string;
}

export interface StoreWithStats {
  id: string;
  name: string;
  location: string;
  created_at: string;
  total_units: number;
  product_count: number;
  low_stock_count: number;
}

export interface InventoryItem {
  id: string;
  product_id: string;
  sku: string;
  product_name: string;
  category: string;
  unit_price: string | number;
  reorder_threshold: number;
  target_stock: number;
  store_id: string;
  store_name: string;
  store_location: string;
  quantity: number;
  is_low_stock: boolean;
  updated_at: string;
}

export type MovementType = 'IN' | 'OUT' | 'ADJUSTMENT' | 'TRANSFER' | 'PO_RECEIPT';

export interface StockMovement {
  id: string;
  product_id: string;
  sku: string;
  product_name: string;
  store_id: string;
  store_name: string;
  movement_type: MovementType;
  quantity: number;
  reference: string;
  created_by: string | null;
  created_by_name: string | null;
  created_at: string;
}

export type PurchaseOrderStatus =
  | 'DRAFT'
  | 'PENDING'
  | 'APPROVED'
  | 'ORDERED'
  | 'RECEIVED'
  | 'CANCELLED';

export interface PurchaseOrderSummary {
  id: string;
  store_id: string;
  store_name: string;
  status: PurchaseOrderStatus;
  total_amount: string | number;
  created_by: string | null;
  created_by_name: string | null;
  notes: string;
  item_count: number;
  created_at: string;
  updated_at: string;
}

export interface PurchaseOrderItemView {
  id: string;
  purchase_order_id: string;
  product_id: string;
  sku: string;
  product_name: string;
  quantity: number;
  unit_price: string | number;
  line_total: string | number;
}

export interface PurchaseOrderDetail {
  id: string;
  store_id: string;
  store_name: string;
  status: PurchaseOrderStatus;
  total_amount: string | number;
  created_by: string | null;
  created_by_name: string | null;
  notes: string;
  items: PurchaseOrderItemView[];
  created_at: string;
  updated_at: string;
}

export type ReplenishmentStatus = 'PENDING' | 'ORDERED' | 'DISMISSED';

export interface ReplenishmentSuggestion {
  id: string;
  product_id: string;
  sku: string;
  product_name: string;
  category: string;
  unit_price: string | number;
  store_id: string;
  store_name: string;
  current_stock: number;
  reorder_threshold: number;
  target_stock: number;
  suggested_quantity: number;
  estimated_cost: string | number;
  status: ReplenishmentStatus;
  purchase_order_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface GenerateReplenishmentResponse {
  generated_count: number;
  skipped_duplicates: number;
  evaluated_pairs: number;
  suggestions: ReplenishmentSuggestion[];
}

export interface CategoryInventory {
  category: string;
  units: number;
  valuation: string | number;
  product_count: number;
}

export interface MovementTrendPoint {
  date: string;
  stock_in: number;
  stock_out: number;
  adjustments: number;
}

export interface StoreLowStockPoint {
  store_name: string;
  low_stock_count: number;
  total_units: number;
}

export interface PurchaseOrderTrendPoint {
  date: string;
  order_count: number;
  total_amount: string | number;
}

export interface DashboardSummary {
  total_products: number;
  total_stores: number;
  total_inventory_units: number;
  low_stock_products: number;
  pending_purchase_orders: number;
  pending_replenishment_suggestions: number;
  inventory_valuation: string | number;
  inventory_by_category: CategoryInventory[];
  movement_trends: MovementTrendPoint[];
  low_stock_by_store: StoreLowStockPoint[];
  purchase_order_trends: PurchaseOrderTrendPoint[];
}

export interface AiStatusResponse {
  llm_configured: boolean;
  mode: 'llm' | 'rule-based';
  provider: string;
  model: string | null;
  available_tools: string[];
}

export interface AiChatResponse {
  answer: string;
  mode: 'llm' | 'rule-based';
  provider: string;
  tools_used: string[];
  data_preview: Record<string, unknown> | null;
}

export interface ApiErrorPayload {
  error?: {
    code?: string;
    message?: string;
  };
}

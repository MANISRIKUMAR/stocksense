-- Replenishment suggestions table with partial unique constraint
-- preventing duplicate PENDING suggestions for the same product & store.

CREATE TABLE IF NOT EXISTS replenishment_suggestions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id UUID NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    store_id UUID NOT NULL REFERENCES stores(id) ON DELETE CASCADE,
    current_stock INTEGER NOT NULL CHECK (current_stock >= 0),
    reorder_threshold INTEGER NOT NULL CHECK (reorder_threshold >= 0),
    target_stock INTEGER NOT NULL CHECK (target_stock >= 0),
    suggested_quantity INTEGER NOT NULL CHECK (suggested_quantity > 0),
    status VARCHAR(32) NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'ORDERED', 'DISMISSED')),
    purchase_order_id UUID REFERENCES purchase_orders(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_pending_replenishment
    ON replenishment_suggestions (product_id, store_id)
    WHERE status = 'PENDING';

CREATE INDEX IF NOT EXISTS idx_replenishment_status ON replenishment_suggestions(status);
CREATE INDEX IF NOT EXISTS idx_replenishment_store_id ON replenishment_suggestions(store_id);

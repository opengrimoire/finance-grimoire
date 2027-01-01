-- The currency of each typed price, for example MXN. The prices that were here before were typed in dollars.
ALTER TABLE typed_prices ADD COLUMN currency TEXT NOT NULL DEFAULT 'USD';

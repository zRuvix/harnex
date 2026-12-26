-- Whether a line is something an agent said on the way, or something it did.
ALTER TABLE logs ADD COLUMN said INTEGER NOT NULL DEFAULT 0;

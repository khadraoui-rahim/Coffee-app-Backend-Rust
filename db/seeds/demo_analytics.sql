-- Optional demo analytics seed: 45 days of completed orders & reviews
-- Run manually against local/dev Postgres so Daily/Weekly/Monthly charts show rich trends.
-- Safe to run after db/seeds/seed_data.sql and at least 1 existing user in `users`.

DO $$
DECLARE
    demo_user_id INT;
    coffee_ids INT[];
    day_offset INT;
    ord_id UUID;
    cid INT;
    qty INT;
    unit_price NUMERIC(10,2);
    line_sub NUMERIC(10,2);
    ord_total NUMERIC(10,2);
    ts TIMESTAMPTZ;
BEGIN
    SELECT id INTO demo_user_id FROM users ORDER BY id LIMIT 1;
    IF demo_user_id IS NULL THEN
        RAISE NOTICE 'No users found; skip demo_analytics seed.';
        RETURN;
    END IF;

    SELECT ARRAY_AGG(id ORDER BY id) INTO coffee_ids FROM (SELECT id FROM coffees LIMIT 8) sub;
    IF coffee_ids IS NULL OR array_length(coffee_ids, 1) = 0 THEN
        RAISE NOTICE 'No coffees found; skip demo_analytics seed.';
        RETURN;
    END IF;

    FOR day_offset IN 0..44 LOOP
        ts := NOW() - (day_offset || ' days')::INTERVAL;
        ord_id := gen_random_uuid();
        cid := coffee_ids[1 + (day_offset % array_length(coffee_ids, 1))];
        qty := 1 + (day_offset % 3);
        SELECT ROUND(price::numeric, 2) INTO unit_price FROM coffees WHERE id = cid;
        line_sub := unit_price * qty;
        ord_total := line_sub;

        INSERT INTO orders (id, user_id, status, payment_status, total_price, created_at, updated_at)
        VALUES (ord_id, demo_user_id, 'completed', 'paid', ord_total, ts, ts);

        INSERT INTO order_items (order_id, coffee_item_id, quantity, price_snapshot, subtotal)
        VALUES (ord_id, cid, qty, unit_price, line_sub);
    END LOOP;
END $$;

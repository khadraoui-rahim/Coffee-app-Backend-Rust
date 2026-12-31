-- Idempotent curated coffee catalog seed (BE #18)
INSERT INTO coffees (image_url, name, coffee_type, price, rating)
SELECT v.image_url, v.name, v.coffee_type, v.price, v.rating
FROM (VALUES
    ('https://images.unsplash.com/photo-1510591509098-f4fdc6d0ff04?w=600', 'Espresso', 'Single Shot', 3.50, 4.8),
    ('https://images.unsplash.com/photo-1572442388796-11668a67e53d?w=600', 'Cappuccino', 'With Chocolate', 4.50, 4.9),
    ('https://images.unsplash.com/photo-1461023058943-07fcbe16d735?w=600', 'Caffe Latte', 'Silky Milk', 4.25, 4.7),
    ('https://images.unsplash.com/photo-1485808191679-5f86510681a2?w=600', 'Americano', 'Double Shot', 3.50, 4.6),
    ('https://images.unsplash.com/photo-1517487881594-2787fef5ebf7?w=600', 'Iced Latte', 'Cold Latte', 4.75, 4.8),
    ('https://images.unsplash.com/photo-1511920170033-f8396924c348?w=600', 'Espresso Macchiato', 'Velvet Foam', 3.75, 4.6),
    ('https://images.unsplash.com/photo-1514432324607-a09d9b4aefdd?w=600', 'Flat White', 'Microfoam', 4.25, 4.8),
    ('https://images.unsplash.com/photo-1509042239860-f550ce710b93?w=600', 'Cortado', 'Balanced Milk', 3.60, 4.7),
    ('https://images.unsplash.com/photo-1497935586351-b67a49e012bf?w=600', 'Affogato', 'With Gelato', 5.50, 5.0),
    ('https://images.unsplash.com/photo-1545665225-b23b99e4d45e?w=600', 'Cold Brew', 'Slow Steeped', 4.50, 4.6),
    ('https://images.unsplash.com/photo-1578374173705-0a5dc3c8d4e5?w=600', 'Turkish Coffee', 'Traditional', 3.25, 4.5),
    ('https://images.unsplash.com/photo-1507133750040-4a8f57021571?w=600', 'Vanilla Cold Brew', 'Sweet Cream', 4.95, 4.7),
    ('https://images.unsplash.com/photo-1495474472287-4d71bcdd2085?w=600', 'Hazelnut Latte', 'Nutty Roast', 4.85, 4.8),
    ('https://images.unsplash.com/photo-1447933601403-0c6688de566e?w=600', 'Ethiopian Pour Over', 'Single Origin', 5.20, 4.9),
    ('https://images.unsplash.com/photo-1517701604599-bb29b565090c?w=600', 'Iced Mocha', 'Dark Cocoa', 5.10, 4.8)
) AS v(image_url, name, coffee_type, price, rating)
WHERE NOT EXISTS (
    SELECT 1 FROM coffees c WHERE LOWER(c.name) = LOWER(v.name)
);

SELECT COUNT(*) AS total_coffees FROM coffees;

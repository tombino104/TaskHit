-- I rientri tornano a pesare nel grafico della settimana (#78).
UPDATE labels SET in_chart = 1 WHERE name LIKE 'Rientro%' AND days_off = 0;

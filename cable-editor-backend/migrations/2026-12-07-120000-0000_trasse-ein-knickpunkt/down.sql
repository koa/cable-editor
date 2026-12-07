create or replace view trassen_mit_endpunkten(id, sa_id, sa_name, sz_id, sz_name, geom) as
SELECT t.id,
       sa.id                                                                      AS sa_id,
       sa.name                                                                    AS sa_name,
       sz.id                                                                      AS sz_id,
       sz.name                                                                    AS sz_name,
       st_makeline(ARRAY [sa.geom, t.geom, sz.geom]) ::geometry(LineString, 2056) AS geom
FROM trasse t
         JOIN schacht sa ON t.schacht_a = sa.id
         JOIN schacht sz ON t.schacht_z = sz.id;

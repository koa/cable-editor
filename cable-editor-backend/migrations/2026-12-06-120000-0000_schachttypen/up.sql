-- The default Schacht types of docs/schachttypen.md. The types of the first migration are renamed
-- (their Schächte keep them) and get the new icons and Objektart; a type missing is added. The
-- inner dimensions stay as they are: they depend on the diameter of each type's Schächte.

-- Spleissschacht: underground, with a splice closure
update schacht_typ
set icon            = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="44" fill="#0d47a1" stroke="#ffffff" stroke-width="6"/><line x1="10" y1="50" x2="90" y2="50" stroke="#ffffff" stroke-width="8" stroke-linecap="round"/><rect x="26" y="34" width="48" height="32" rx="16" fill="#ffffff"/><rect x="36" y="44" width="28" height="12" rx="6" fill="#0d47a1"/></svg>',
    lkmap_objektart = 'Schacht_rund'
where name = 'Spleissschacht';
insert into schacht_typ (name, icon, lkmap_objektart)
select 'Spleissschacht', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="44" fill="#0d47a1" stroke="#ffffff" stroke-width="6"/><line x1="10" y1="50" x2="90" y2="50" stroke="#ffffff" stroke-width="8" stroke-linecap="round"/><rect x="26" y="34" width="48" height="32" rx="16" fill="#ffffff"/><rect x="36" y="44" width="28" height="12" rx="6" fill="#0d47a1"/></svg>', 'Schacht_rund'
where not exists (select from schacht_typ where name = 'Spleissschacht');

-- Durchgangsschacht: underground, cables only pass through (was Kreuzung)
update schacht_typ
set name = 'Durchgangsschacht'
where name = 'Kreuzung'
  and not exists (select from schacht_typ where name = 'Durchgangsschacht');
update schacht_typ
set icon            = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="41" fill="#ffffff" stroke="#0d47a1" stroke-width="12"/><line x1="4" y1="50" x2="96" y2="50" stroke="#0d47a1" stroke-width="12" stroke-linecap="round"/></svg>',
    lkmap_objektart = 'Schacht_rund'
where name = 'Durchgangsschacht';
insert into schacht_typ (name, icon, lkmap_objektart)
select 'Durchgangsschacht', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="41" fill="#ffffff" stroke="#0d47a1" stroke-width="12"/><line x1="4" y1="50" x2="96" y2="50" stroke="#0d47a1" stroke-width="12" stroke-linecap="round"/></svg>', 'Schacht_rund'
where not exists (select from schacht_typ where name = 'Durchgangsschacht');

-- BEP: the Building Entry Point (was Hausanschluss)
update schacht_typ
set name = 'BEP'
where name = 'Hausanschluss'
  and not exists (select from schacht_typ where name = 'BEP');
update schacht_typ
set icon            = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><path d="M 50,5 L 95,44 L 86,44 L 86,94 L 14,94 L 14,44 L 5,44 Z" fill="#1b5e20" stroke="#ffffff" stroke-width="5" stroke-linejoin="round"/><rect x="36" y="54" width="28" height="30" rx="4" fill="#ffffff"/><circle cx="50" cy="69" r="7" fill="#1b5e20"/></svg>',
    lkmap_objektart = 'Bauwerk'
where name = 'BEP';
insert into schacht_typ (name, icon, lkmap_objektart)
select 'BEP', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><path d="M 50,5 L 95,44 L 86,44 L 86,94 L 14,94 L 14,44 L 5,44 Z" fill="#1b5e20" stroke="#ffffff" stroke-width="5" stroke-linejoin="round"/><rect x="36" y="54" width="28" height="30" rx="4" fill="#ffffff"/><circle cx="50" cy="69" r="7" fill="#1b5e20"/></svg>', 'Bauwerk'
where not exists (select from schacht_typ where name = 'BEP');

-- Rack: where the patch panels hang (not "Patchpanel": a panel is what hangs in a Schacht)
update schacht_typ
set icon            = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><rect x="5" y="17" width="90" height="66" rx="8" fill="#6a1b9a" stroke="#ffffff" stroke-width="5"/><g fill="#ffffff"><rect x="18" y="32" width="12" height="12" rx="2"/><rect x="37" y="32" width="12" height="12" rx="2"/><rect x="56" y="32" width="12" height="12" rx="2"/><rect x="75" y="32" width="8" height="12" rx="2"/><rect x="18" y="56" width="12" height="12" rx="2"/><rect x="37" y="56" width="12" height="12" rx="2"/><rect x="56" y="56" width="12" height="12" rx="2"/><rect x="75" y="56" width="8" height="12" rx="2"/></g></svg>',
    lkmap_objektart = 'Bauwerk'
where name = 'Rack';
insert into schacht_typ (name, icon, lkmap_objektart)
select 'Rack', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><rect x="5" y="17" width="90" height="66" rx="8" fill="#6a1b9a" stroke="#ffffff" stroke-width="5"/><g fill="#ffffff"><rect x="18" y="32" width="12" height="12" rx="2"/><rect x="37" y="32" width="12" height="12" rx="2"/><rect x="56" y="32" width="12" height="12" rx="2"/><rect x="75" y="32" width="8" height="12" rx="2"/><rect x="18" y="56" width="12" height="12" rx="2"/><rect x="37" y="56" width="12" height="12" rx="2"/><rect x="56" y="56" width="12" height="12" rx="2"/><rect x="75" y="56" width="8" height="12" rx="2"/></g></svg>', 'Bauwerk'
where not exists (select from schacht_typ where name = 'Rack');

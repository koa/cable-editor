-- Back to the types of the first migration, with their icons; Rack goes if no Schacht has it.
delete
from schacht_typ
where name = 'Rack'
  and not exists (select from schacht where schacht.typ = schacht_typ.id);
update schacht_typ
set name            = 'Hausanschluss',
    icon            = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="45" stroke="#2e7d32" stroke-width="8" fill="#e8f5e9"/><rect x="30" y="30" width="40" height="40" rx="5" fill="#2e7d32"/><circle cx="50" cy="50" r="5" fill="#ffffff"/></svg>',
    lkmap_objektart = 'Schacht_rund'
where name = 'BEP'
  and not exists (select from schacht_typ where name = 'Hausanschluss');
update schacht_typ
set name = 'Kreuzung',
    icon = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="45" stroke="#c62828" stroke-width="8" fill="#ffebee"/><path d="M 50,20 L 50,80 M 20,50 L 80,50" stroke="#c62828" stroke-width="12" stroke-linecap="round"/><path d="M 40,40 L 60,60 M 60,40 L 40,60" stroke="#c62828" stroke-width="6" stroke-linecap="round"/></svg>'
where name = 'Durchgangsschacht'
  and not exists (select from schacht_typ where name = 'Kreuzung');
update schacht_typ
set icon = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><rect x="10" y="10" width="80" height="80" rx="8" stroke="#01579b" stroke-width="8" fill="#e1f5fe"/><rect x="25" y="30" width="50" height="40" rx="3" stroke="#01579b" stroke-width="4" fill="none"/><line x1="35" y1="40" x2="65" y2="40" stroke="#01579b" stroke-width="4" stroke-linecap="round"/><line x1="35" y1="50" x2="65" y2="50" stroke="#01579b" stroke-width="4" stroke-linecap="round"/><line x1="35" y1="60" x2="50" y2="60" stroke="#01579b" stroke-width="4" stroke-linecap="round"/></svg>'
where name = 'Spleissschacht';

-- Optional school ("trường") tag an author sets when publishing a template or document to the library.
alter table exam_templates add column school text;
alter table study_documents add column school text;

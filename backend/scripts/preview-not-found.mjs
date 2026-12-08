export default {
  fetch() {
    return Response.json(
      { error: 'preview da API não encontrado' },
      { status: 404 },
    );
  },
};

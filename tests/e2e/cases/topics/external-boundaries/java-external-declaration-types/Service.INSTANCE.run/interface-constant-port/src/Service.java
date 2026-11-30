import normalizer.intrinsics.N;

interface Client {
    int MAX = 1;

    int fetch(int id);
}

class ClientImpl implements Client {
    public int fetch(int id) { return id; }
}

class Service {
    @N.External
    private final Client client;

    Service(Client client) { this.client = client; }

    static final Service INSTANCE = new Service(new ClientImpl());

    int run(int id) { return client.fetch(id); }
}

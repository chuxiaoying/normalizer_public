import normalizer.intrinsics.N;

class Client { native int fetch(int id); }

class Base { Client client; }

class Service extends Base {
    @N.External
    private Client client;

    Service(Client client) { super.client = client; }

    static final Service INSTANCE = new Service(new Client());

    int run(int id) { return client.fetch(id); }
}

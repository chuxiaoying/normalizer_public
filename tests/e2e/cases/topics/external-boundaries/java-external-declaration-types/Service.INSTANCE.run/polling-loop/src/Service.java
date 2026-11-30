import normalizer.intrinsics.N;

class Client { native int ready(int id); native int poll(int id); }

class Service {
    @N.External
    private final Client client;

    Service(Client client) { this.client = client; }

    static final Service INSTANCE = new Service(new Client());

    int run(int id) {
        while (client.ready(id) == 0) {
            client.poll(id);
        }
        return id;
    }
}

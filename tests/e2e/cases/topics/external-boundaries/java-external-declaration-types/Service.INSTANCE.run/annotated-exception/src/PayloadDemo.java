import normalizer.intrinsics.N;

@Deprecated
class PortError extends RuntimeException {
    int payload;
}

class Client { native int fetch(int id) throws PortError; }

class Service {
    @N.External
    private final Client client;

    Service(Client client) { this.client = client; }

    static final Service INSTANCE = new Service(new Client());

    int run(int id) {
        return client.fetch(id);
    }
}

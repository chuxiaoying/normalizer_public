import normalizer.intrinsics.N;

class Client { native int fetch(int id); }

class Service {
    @N.External
    private final Client client;

    Service(Client client) { this.client = client; }

    static final Service INSTANCE = new Service(new Client());

    static int helper(int x) {
        int y = x;
        y = y + 1;
        return y;
    }

    int run(int id) { return helper(id) + client.fetch(id); }
}

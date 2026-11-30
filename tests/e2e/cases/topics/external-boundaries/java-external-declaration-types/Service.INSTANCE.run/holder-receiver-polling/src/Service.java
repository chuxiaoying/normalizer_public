import normalizer.intrinsics.N;

class Client {
    native boolean ready(int id);
    native int poll(int id);
}

class Holder { Client client; }

class Service {
    @N.External
    private final Client client;

    Service(Client client) { this.client = client; }

    static final Service INSTANCE = new Service(new Client());

    int run(int id) {
        Holder holder = new Holder();
        while (holder.client.ready(id) == true) {
            holder.client.poll(id);
        }
        return id;
    }
}

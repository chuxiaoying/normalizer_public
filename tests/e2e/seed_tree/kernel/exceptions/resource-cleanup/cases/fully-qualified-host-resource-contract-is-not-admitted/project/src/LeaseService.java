import normalizer.intrinsics.N;

class Lease {
    boolean released;
}

class Rejected extends RuntimeException {}

class LocalResource implements java.lang.AutoCloseable {
    private final Lease lease;

    LocalResource(Lease lease) { this.lease = lease; }

    int read(int amount) {
        if (amount < 0) throw new Rejected();
        return amount + 1;
    }

    public void close() { lease.released = true; }
}

class LeaseService {
    @N.EntryState
    Lease lease = new Lease();

    int read(int amount) {
        try (LocalResource resource = new LocalResource(lease)) {
            return resource.read(amount);
        }
    }
}

class Beans {
    static final LeaseService ENTRY = new LeaseService();
}

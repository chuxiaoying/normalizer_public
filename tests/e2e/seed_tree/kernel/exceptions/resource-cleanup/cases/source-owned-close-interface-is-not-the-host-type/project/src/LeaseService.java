import normalizer.intrinsics.N;

class Lease {
    boolean released;
}

class Rejected extends RuntimeException {}

interface AutoCloseable { void close(); }

class LocalResource implements AutoCloseable {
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
        LocalResource resource = new LocalResource(lease);
        try {
            return resource.read(amount);
        } finally {
            resource.close();
        }
    }
}

class Beans {
    static final LeaseService ENTRY = new LeaseService();
}

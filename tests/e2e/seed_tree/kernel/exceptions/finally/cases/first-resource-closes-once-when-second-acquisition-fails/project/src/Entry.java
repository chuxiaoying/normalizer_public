import normalizer.intrinsics.N;

final class Lease {
    final Entry owner;
    final int releaseAmount;

    Lease(Entry owner, int releaseAmount) {
        this.owner = owner;
        this.releaseAmount = releaseAmount;
    }

    void close() {
        owner.attempts += releaseAmount;
    }
}

final class Entry {
    static final Entry INSTANCE = new Entry();
    @N.EntryState int attempts;

    int run() {
        try {
            Lease first = new Lease(this, 10);
            try {
                Lease second = new Lease(this, (new int[]{})[0]);
                try {
                    attempts += 100;
                } finally {
                    second.close();
                }
            } finally {
                first.close();
            }
        } catch (ArrayIndexOutOfBoundsException missing) {
            return 7;
        } finally {
            attempts += 1;
        }
        return 9;
    }
}

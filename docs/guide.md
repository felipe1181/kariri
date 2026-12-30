# Kariri in one page

Kariri is a compiled language for back ends. Check a file with `kariri check file.kri`. Each error says how to fix it.

## A service

```kri
type Status = open | paid | refused(reason: Str)

type Report = { count: Int, total: Money }

table User {
  id: Id                        // every table has one, given by the database
  email: Email unique           // a repeated value fails with status 409
  key: Str unique
}

table Order {
  id: Id
  owner: Id
  item: Str(1..200)             // limits are checked when data comes in
  price: Money
  note: Str?                    // may be absent
  status: Status = open
  created: Time = now()
}

fn caller(request: Request) -> User! {
  let key = request.header("x-key").or_fail("no key")?
  User.where(u => u.key == key).first()?.or_fail("wrong key")
}

api /orders auth caller {       // or `public`; routes see the variable `caller`
  get (limit: Int(1..100) = 20) -> [Order]! {
    Order.where(o => o.owner == caller.id).sort(desc: o => o.created).take(limit)
  }

  post (item: Str(1..200), price: Money) -> Order! {
    let order = Order.insert(owner: caller.id, item, price)?   // `item` means `item: item`
    receipt(caller.email, order.item)?                         // goes to the queue
    order
  }

  get /:id (id: Id) -> Order! {
    let order = Order.find(id)?
    if order.owner != caller.id { fail("not yours", status: 403) }
    order
  }

  post /:id/pay (id: Id) -> Order! {
    atomic {                    // no other request can pay the same order
      let order = Order.find(id)?
      if order.status != open { fail("not open", status: 409) }
      order.update(status: paid)
    }
  }
}

queue receipt(to: Email, item: Str) retry 5 {
  mail.send(to, subject: "Thanks", body: "You bought " + item)
}

cron "0 3 * * *" {
  Order.where(o => o.status == open && o.created < now() - 90d).delete()?
}

ai classify(text: Str) -> Status {
  budget: 0.01 usd              // optional, as are `model: fast` and `tools: [Order.find]`
  "Say if the message is about an open or a paid order."
}

actor Counter {                 // one message at a time; use it with Counter.at("home").add(1)?
  var total = 0
  fn add(n: Int) -> Int {
    total += n
    total
  }
}

test "orders start open" {
  mock caller => User(email: "a@b.com", key: "k")
  let order = post /orders(item: "book", price: 10 usd)?
  assert order.status == open
}
```

## Plain code

```kri
fn describe(status: Status) -> Str {
  match status {                // must cover every case; `_` is the rest
    open => "open"
    paid => "paid"
    refused(reason) => "refused: " + reason
  }
}

fn summary(orders: [Order]) -> {Str: Report} {
  var out: {Str: Report} = {}
  for (item, group) in orders.group(o => o.item) {
    out[item] = Report(count: group.len, total: group.sum(o => o.price))
  }
  out
}

fn count_words(text: Str) -> {Str: Int} {
  var counts: {Str: Int} = {}
  for word in text.lower().split(" ") {
    counts[word] = counts[word].or(0) + 1
  }
  counts
}

fn statuses(urls: [Str]) -> [Int]! {
  urls.par(max: 10, url => http.get(url, timeout: 2s)?.status)
}
```

## Rules

- The last line of a block is its value. There is no `;`, `null`, `async`, `class`, `import` or text interpolation.
- `let` never changes and `var` does. Lists, maps and records are values: assigning one copies it.
- Types: `Int Float Str Bool Email Id Time Duration Money Secret`, `[T]`, `{K: V}`, `(A, B)`, `T?`, `T!`. Nothing converts by itself: use `.to_str()`, `.to_int()`, `.to_float()`, `.to_email()`, `.to_id()`. Reading text can fail: `"3".to_int()?`.
- `T?` may be absent: `x.or(value)`, `x?.field`, `if x is some(v) { ... }`, `x == none`, `x.or_fail("message", status: 404)?`. After `?.` the rest of the chain is skipped if there is nothing, so go on with a plain dot: `x?.name.len`.
- `T!` may fail: `x?` hands the failure to the caller, whose result must have `!`. Also `x.or(value)`, `x.ok()` gives `T?`, and `match x { ok(v) => ... err(e) => e.message }`. `fail("message", status: 404)` fails.
- Records, rows and variants are built with names: `Report(count: 1, total: 2 usd)`.
- `atomic { ... }?` makes several reads and writes happen together or not at all. Use it when a write depends on a read. It cannot use `http`, `mail`, `ai` or actors; call a queue instead.
- Loops: `for x in list`, `while condition`, `break`, `continue`.
- `a..b` has `a` and not `b`. `list[-1]` is the last item. `map[key]` gives `V?`.
- Tuples: `(1, "a")`, taken apart by `let (a, b) = pair`, `for (k, v) in map` and `(a, b) => a`.

## Members

- List: `len first last max min`, `push(x) pop() insert(at, x) remove(at) contains(x) reverse() unique() take(n) skip(n) enumerate() sort() sum() join(sep) to_map()`, and with a function `map where find any all count sum sort group par`. Descending: `sort(desc: x => x.age)`.
- Map: `len keys values`, `contains(k) remove(k)`.
- Str: `len`, `split(sep) chars() contains(s) starts_with(s) ends_with(s) replace(a, b) trim() lower() upper() reverse() take(n) skip(n)`.
- Number: `abs() round() sqrt()`. Time: `year month day hour minute second weekday`. Duration (`2s`, `90d`): `days hours minutes seconds`, each a Float.
- Table: `find(id) insert(...) all() where(f) count()`. After `where` or `all`: `sort take skip first() count() sum(f) update(field: x) delete()`; add `?` to read the rows. Row: `row.update(field: x)?`, `row.delete()?`.
- `http.get(url)`, `http.post(url, body: text)`, also `put patch delete`, with `timeout: headers: token:`. The response has `status`, `body` and `json()`, as in `let user: User = response.json()?`.
- Functions: `print(x) max(a, b) min(a, b) now() fail(message)`, and `env("NAME")`, a `Secret` compared by `secret.matches(text)`.

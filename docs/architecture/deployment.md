# Deployment view

> **Planned.** Packages for AWS belong to stage 5 of the [plan](../plan.md).

A service is one binary. It can run on EC2, Fargate or Lambda without installing a runtime, and arm64 is the main target.

```mermaid
flowchart TB
  source["Service in Kariri"] --> build["kariri build"]
  build --> container["Small container"]
  build --> zip["Lambda package"]

  subgraph aws["AWS"]
    lb["Load balancer"] --> fargate["Fargate or EC2, arm64"]
    gateway["API Gateway or function URL"] --> lambda["Lambda, arm64"]
    fargate --> db[("RDS Postgres")]
    lambda --> db
    secrets["Secrets Manager"] --> fargate
    secrets --> lambda
  end
  container --> fargate
  zip --> lambda
  fargate --> model["AI provider"]
  lambda --> model

  classDef planned stroke-dasharray: 5 4
  class source,build,container,zip,lb,fargate,gateway,lambda,db,secrets,model planned
```

## Which one to choose

```mermaid
flowchart TD
  start["What is the traffic like?"] --> steady{"Constant and high?"}
  steady -->|yes| server["Fargate or EC2"]
  steady -->|no| lambda["Lambda"]

  classDef planned stroke-dasharray: 5 4
  class start,steady,server,lambda planned
```

- **Constant, high traffic:** a server is where native speed lowers the bill most, because each machine handles more users.
- **Rare or irregular traffic:** Lambda charges only for use. In small functions the language barely changes the bill, so the gain is a fast start.

The database and the model remain on the bill. The runtime will group queries, limit connections and reuse repeated AI answers where the code allows it.

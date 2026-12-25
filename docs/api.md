# API Specification

this document defines the GraphQL API specification.

## Endpoints

- **development**: http://localhost:17231/graphql
- **GraphiQL IDE**: http://localhost:17231/admin/graphiql
- **health check**: http://localhost:17231/health returns 200 when the database is reachable and 503 otherwise

## Schema

### Query

```graphql
type Query {
  hello: String!
  version: String!
  currentUser: User!
  awsCredentials: [AwsCredential!]!
  awsCredential(id: UUID!): AwsCredential!
  ec2AmiImportTasks(filter: Ec2AmiImportTaskFilter): [Ec2AmiImportTask!]!
  ec2AmiImportTask(id: UUID!): Ec2AmiImportTask!
}
```

### Mutation

```graphql
type Mutation {
  login(email: String!, password: String!): String!
  logout: Boolean!
  registerTenant(input: RegisterTenantInput!): Tenant!
  createUser(input: CreateUserInput!): User!
  createAwsCredential(input: CreateAwsCredentialInput!): AwsCredential!
  updateAwsCredential(
    id: UUID!
    input: UpdateAwsCredentialInput!
  ): AwsCredential!
  deleteAwsCredential(id: UUID!): Boolean!
  syncImportImageTasks(awsCredentialId: UUID!): [Ec2AmiImportTask!]!
}
```

### Types

```graphql
type User {
  id: UUID!
  tenantId: UUID!
  email: String!
  name: String!
  createdAt: DateTime!
  updatedAt: DateTime!
}

type Tenant {
  id: UUID!
  name: String!
  slug: String!
  createdAt: DateTime!
  updatedAt: DateTime!
  isActive: Boolean!
}

input RegisterTenantInput {
  name: String!
  slug: String!
  adminEmail: String!
  adminName: String!
  adminPassword: String!
}

input CreateUserInput {
  email: String!
  name: String!
  password: String!
}

type AwsCredential {
  id: UUID!
  tenantId: UUID!
  name: String!
  region: String!
  createdAt: DateTime!
  updatedAt: DateTime!
}

input CreateAwsCredentialInput {
  name: String!
  accessKeyId: String!
  secretAccessKey: String!
  region: String!
}

input UpdateAwsCredentialInput {
  name: String
  region: String
}

type Ec2AmiImportTask {
  id: UUID!
  tenantId: UUID!
  awsCredentialId: UUID!
  importTaskId: String!
  status: String!
  statusMessage: String
  imageId: String
  architecture: String
  description: String
  hypervisor: String
  licenseType: String
  platform: String
  progress: String
  snapshotDetails: JSON
  tags: JSON
  createdAt: DateTime!
  updatedAt: DateTime!
}

input Ec2AmiImportTaskFilter {
  awsCredentialId: UUID
  status: String
  importTaskId: String
  limit: Int
  offset: Int
}

scalar DateTime
scalar UUID
scalar JSON
```

## Authentication

all authenticated requests must include a JWT token in the Authorization header:

```
Authorization: Bearer <token>
```

the token is obtained via the `login` mutation and contains:

- user_id (sub)
- tenant_id
- email
- expiration (24 hours)

the middleware automatically extracts the tenant context from the token and makes it available to all GraphQL resolvers.

## Error Handling

uses standard GraphQL error responses. errors raised by resolvers carry one of
these codes in `extensions.code`:

- `UNAUTHENTICATED`: missing or invalid token, rejected sign-in, or inactive tenant at sign-in
- `BAD_USER_INPUT`: input that fails validation
- `NOT_FOUND`: the record does not exist in the current tenant
- `CONFLICT`: the tenant slug or user email already exists
- `UPSTREAM_ERROR`: the AWS API rejected or failed the request
- `INTERNAL_SERVER_ERROR`: details are in the backend log only

```json
{
  "errors": [
    {
      "message": "error message",
      "locations": [{ "line": 2, "column": 3 }],
      "path": ["fieldName"],
      "extensions": { "code": "BAD_USER_INPUT" }
    }
  ],
  "data": null
}
```

## Input Validation

- names must not be blank
- slugs, emails and AWS keys must not be blank or contain whitespace
- emails must have the form `local@domain`
- text values are limited to 255 characters
- passwords must be 1 to 71 bytes
- regions must contain only lowercase letters, digits and inner hyphens

## Usage Examples

### register tenant

```graphql
mutation {
  registerTenant(
    input: {
      name: "My Organization"
      slug: "my-org"
      adminEmail: "admin@example.com"
      adminName: "Admin User"
      adminPassword: "securepassword"
    }
  ) {
    id
    name
    slug
    isActive
  }
}
```

### login

```graphql
mutation {
  login(email: "admin@example.com", password: "securepassword")
}
```

response:

```json
{
  "data": {
    "login": "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9..."
  }
}
```

an email is unique within a tenant, not across tenants. when several tenants
have a user with the same email, the password selects the account; active
tenants and older accounts are checked first, up to 10 accounts.

### get current user

```graphql
query {
  currentUser {
    id
    email
    name
    tenantId
  }
}
```

### create user (requires authentication)

```graphql
mutation {
  createUser(
    input: { email: "user@example.com", name: "New User", password: "password" }
  ) {
    id
    email
    name
  }
}
```

### logout

```graphql
mutation {
  logout
}
```

### create AWS credential (requires authentication)

```graphql
mutation {
  createAwsCredential(
    input: {
      name: "Production Account"
      accessKeyId: "AKIAIOSFODNN7EXAMPLE"
      secretAccessKey: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"
      region: "us-east-1"
    }
  ) {
    id
    name
    region
    createdAt
  }
}
```

note: credentials are encrypted before storage and never returned in query responses.

### list AWS credentials (requires authentication)

```graphql
query {
  awsCredentials {
    id
    name
    region
    createdAt
    updatedAt
  }
}
```

### get AWS credential (requires authentication)

```graphql
query {
  awsCredential(id: "uuid-here") {
    id
    name
    region
    createdAt
    updatedAt
  }
}
```

### update AWS credential (requires authentication)

```graphql
mutation {
  updateAwsCredential(
    id: "uuid-here"
    input: { name: "Production Account (Updated)", region: "ap-northeast-1" }
  ) {
    id
    name
    region
    updatedAt
  }
}
```

### delete AWS credential (requires authentication)

```graphql
mutation {
  deleteAwsCredential(id: "uuid-here")
}
```

### sync EC2 AMI import tasks (requires authentication)

```graphql
mutation {
  syncImportImageTasks(awsCredentialId: "uuid-here") {
    id
    importTaskId
    status
    statusMessage
    imageId
    architecture
    platform
    progress
    createdAt
    updatedAt
  }
}
```

fetches all AMI import tasks from AWS API using the specified credential and stores them in the database. returns the list of synced tasks. existing tasks are updated (upsert) and become associated with the credential of the latest sync. all tasks are saved in one transaction.

### list EC2 AMI import tasks (requires authentication)

This query reads previously synced tasks for the tenant identified by the bearer
token; it does not contact AWS. Optional credential ID, status, and import task
ID filters combine with AND and match exact values. Results are ordered by
creation time descending, then by row ID descending for ties.

The default limit is 100, the maximum is 1000, and the default offset is 0.
A zero limit returns no rows. Negative limits or offsets return
`BAD_USER_INPUT`, and missing or invalid authentication returns
`UNAUTHENTICATED` in the GraphQL error extensions.

```graphql
query {
  ec2AmiImportTasks {
    id
    importTaskId
    status
    statusMessage
    imageId
    architecture
    platform
    progress
    createdAt
    updatedAt
  }
}
```

with filtering and pagination:

```graphql
query {
  ec2AmiImportTasks(
    filter: {
      awsCredentialId: "uuid-here"
      status: "completed"
      limit: 20
      offset: 0
    }
  ) {
    id
    importTaskId
    status
    imageId
    progress
  }
}
```

### get EC2 AMI import task (requires authentication)

```graphql
query {
  ec2AmiImportTask(id: "uuid-here") {
    id
    awsCredentialId
    importTaskId
    status
    statusMessage
    imageId
    architecture
    description
    hypervisor
    licenseType
    platform
    progress
    snapshotDetails
    tags
    createdAt
    updatedAt
  }
}
```

## Versioning

current version: v1 (undefined)

due to GraphQL characteristics, avoid breaking changes and handle with field additions.

## Limitations

- query depth limit: 20
- query complexity limit: 500, counting 1 per field and 100 for each `login`, `registerTenant` and `createUser`
- rate limiting: (to be configured)
- max request size: (to be configured)

## Development Notes

### when changing schema

1. update this document
2. modify backend implementation
3. update frontend client code
4. notify both leads of impact

### testing

use GraphiQL IDE to test queries and mutations.

### documentation generation

(note here if planning to introduce tools)
